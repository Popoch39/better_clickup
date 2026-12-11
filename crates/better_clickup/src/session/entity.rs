//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp, WorkspaceOverview};
use gpui_kit::{App, AppContext as _, Context, EventEmitter, Task};

use super::background_budget::BackgroundBudget;
use super::recent_items::RecentItems;
use super::refusal::ends_session;
use super::restore;
use super::selection::{SelectedFolder, SelectedList, SidebarRow};
use super::sign_in::{self, SignInError, SignInMethod};
use super::space_loads::SpaceLoads;
use super::state::{Overview, SessionState, SpaceContentState};
use crate::services::{
    CallbackListener, CredentialStore, RuntimeBridge, clear_caches, forget_credential, random_state,
};

pub struct Session {
    state: SessionState,
    /// The OAuth App users sign in through; without one, only a Personal API Token signs in.
    oauth_app: Option<Arc<OAuthApp>>,
    /// Replaces the public ClickUp API root, for a simulated server.
    base_url: Option<String>,
    /// Where the credential is kept across launches. Without one, a Session lasts for the launch
    /// only.
    credential_store: Option<Arc<dyn CredentialStore>>,
    /// The sign-in in flight. A newer sign-in replaces it, which discards the older result.
    sign_in_task: Option<Task<()>>,
    /// The authorization page the last OAuth sign-in opened in the browser, to open it again while
    /// that sign-in waits.
    oauth_page: Option<String>,
    /// The client of the open Session, kept to load the overview.
    client: Option<Arc<Client>>,
    /// The overview load in flight. A newer load replaces it, which discards the older result.
    overview_task: Option<Task<()>>,
    /// The content of the Spaces of the Workspace shown, with the loads that bring it.
    pub(super) space_loads: SpaceLoads,
    /// The share of the rate limit of the token left to the work done in the background: the
    /// loads of the content of the Spaces and the walk through the Tasks of the Workspace shown.
    pub(super) background: BackgroundBudget,
    /// The Tasks and the Lists opened most recently in the Session, which end with it.
    recent_items: RecentItems,
}

/// The Session revealed a row of the sidebar: what holds it is expanded, and the sidebar
/// scrolls to it.
pub struct Revealed(pub SidebarRow);

impl EventEmitter<Revealed> for Session {}

/// A List was opened in the main area, however it was chosen: from the sidebar or the Command
/// palette, alone or to open one of its Tasks.
pub struct ListOpened;

impl EventEmitter<ListOpened> for Session {}

/// A Folder page was opened in the main area, from the sidebar or the Command palette.
pub struct FolderOpened;

impl EventEmitter<FolderOpened> for Session {}

impl Session {
    /// A Session signed out, that signs in through `oauth_app` when there is one; `base_url`
    /// replaces the public ClickUp API root, for a simulated server.
    pub fn new(oauth_app: Option<OAuthApp>, base_url: Option<String>) -> Self {
        Self {
            state: SessionState::SignedOut { error: None },
            oauth_app: oauth_app.map(Arc::new),
            base_url,
            credential_store: None,
            sign_in_task: None,
            oauth_page: None,
            client: None,
            overview_task: None,
            space_loads: SpaceLoads::default(),
            background: BackgroundBudget::default(),
            recent_items: RecentItems::default(),
        }
    }

    /// Keeps the credential in `store` across launches: a sign-in saves it there, signing out or
    /// a credential ClickUp refuses removes it, and [`Session::restore`] reads it.
    pub fn with_credential_store(mut self, store: Arc<dyn CredentialStore>) -> Self {
        self.credential_store = Some(store);
        self
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    /// The client of the open Session, for what loads apart from it, such as the board of a
    /// List. None without a Session.
    pub fn client(&self) -> Option<Arc<Client>> {
        self.client.clone()
    }

    /// The Workspace the sidebar shows; none until the overview has loaded, and without a
    /// Session.
    pub fn shown_workspace(&self) -> Option<&WorkspaceOverview> {
        let SessionState::SignedIn {
            overview: Overview::Loaded(workspaces),
            selection,
            ..
        } = &self.state
        else {
            return None;
        };
        selection.shown_workspace(workspaces)
    }

    /// The identifier of the Workspace the sidebar shows, as [`Self::shown_workspace`] tells.
    fn shown_workspace_id(&self) -> Option<String> {
        self.shown_workspace()
            .map(|shown| shown.workspace.id.clone())
    }

    /// The Tasks and the Lists opened most recently in the Session, however they were opened.
    pub fn recent_items(&self) -> &RecentItems {
        &self.recent_items
    }

    /// The share of the rate limit of the token left to the work done in the background, which
    /// the walk through the Tasks of the Workspace shown takes its part of.
    pub fn background_budget(&mut self) -> &mut BackgroundBudget {
        &mut self.background
    }

    /// Opens a Session through ClickUp OAuth: the authorization page of ClickUp opens in the
    /// browser, which comes back once the user has authorized the OAuth App there, with a code
    /// exchanged for an Access Token. The overview then loads.
    ///
    /// Nothing happens while a sign-in is under way.
    pub fn sign_in_with_oauth(&mut self, cx: &mut Context<Self>) {
        if self.state.is_signing_in() {
            return;
        }
        match self.open_oauth_sign_in(cx) {
            Ok(work) => self.start_sign_in(SignInMethod::OAuth, work, cx),
            Err(error) => self.state = SessionState::SignedOut { error: Some(error) },
        }
        cx.notify();
    }

    /// Opens the authorization page in the browser again, for a user who closed it while the OAuth
    /// sign-in waits. Nothing happens while no OAuth sign-in waits.
    pub fn open_oauth_page_again(&self, cx: &App) {
        if self.state.signing_in_with() != Some(SignInMethod::OAuth) {
            return;
        }
        if let Some(page) = &self.oauth_page {
            cx.open_url(page);
        }
    }

    /// Listens for the browser to come back, and opens the authorization page of ClickUp in it,
    /// which it keeps to open again. Gives the work that waits for the browser and signs in.
    fn open_oauth_sign_in(
        &mut self,
        cx: &App,
    ) -> Result<
        impl Future<Output = Result<(AuthorizedUser, Client), SignInError>> + Send + 'static,
        SignInError,
    > {
        let app = self
            .oauth_app
            .clone()
            .ok_or(SignInError::OAuthUnavailable)?;
        let listener = CallbackListener::bind().map_err(SignInError::Listen)?;
        let state = random_state();
        let page = app.authorization_url(&listener.redirect_uri(), &state);
        cx.open_url(&page);
        self.oauth_page = Some(page);
        Ok(sign_in::authorize(
            app,
            listener,
            state,
            self.base_url.clone(),
            self.credential_store.clone(),
        ))
    }

    /// Opens a Session with a Personal API Token, then loads the overview.
    ///
    /// The token is trimmed, and an empty one counts as absent: nothing happens, as while a
    /// sign-in is under way.
    pub fn sign_in_with_token(&mut self, token: &str, cx: &mut Context<Self>) {
        let token = token.trim();
        if token.is_empty() || self.state.is_signing_in() {
            return;
        }
        let work = sign_in::check_personal_api_token(
            token.to_owned(),
            self.base_url.clone(),
            self.credential_store.clone(),
        );
        self.start_sign_in(SignInMethod::PersonalApiToken, work, cx);
        cx.notify();
    }

    /// Restores the Session of the credential kept by an earlier launch, without the sign-in
    /// screen: ClickUp is asked for its Authorized User, then the overview loads. The sign-in
    /// screen shows when no credential is kept, or when ClickUp refuses it.
    ///
    /// Nothing happens without a place to keep the credential, or while a sign-in is under way.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.credential_store.clone() else {
            return;
        };
        if self.state.is_signing_in() {
            return;
        }
        let work = restore::restore(store, self.base_url.clone());
        self.state = SessionState::SigningIn {
            method: SignInMethod::StoredCredential,
        };
        self.sign_in_task = Some(RuntimeBridge::load(work, Self::finish_restore, cx));
        cx.notify();
    }

    fn finish_restore(
        &mut self,
        restored: Result<Option<(AuthorizedUser, Client)>, SignInError>,
        cx: &mut Context<Self>,
    ) {
        match restored.transpose() {
            Some(result) => self.finish_sign_in(result, cx),
            None => {
                self.state = SessionState::SignedOut { error: None };
                cx.notify();
            }
        }
    }

    fn start_sign_in(
        &mut self,
        method: SignInMethod,
        work: impl Future<Output = Result<(AuthorizedUser, Client), SignInError>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.state = SessionState::SigningIn { method };
        self.sign_in_task = Some(RuntimeBridge::load(work, Self::finish_sign_in, cx));
    }

    /// Ends the Session, or cancels the sign-in under way: the Authorized User, everything loaded
    /// for it and any request in flight are dropped, and with them the credential kept for the
    /// next launch. The sign-in screen shows at once.
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.end(None, cx);
    }

    /// Drops the Session or the sign-in under way, the credential kept for the next launch and
    /// what was kept of ClickUp to show it sooner, then shows the sign-in screen with `error`.
    fn end(&mut self, error: Option<SignInError>, cx: &mut Context<Self>) {
        self.forget_credential(cx);
        // What was read with the Session does not outlive it on this machine.
        clear_caches(cx);
        self.sign_in_task = None;
        self.overview_task = None;
        self.drop_space_contents();
        self.background = BackgroundBudget::default();
        self.recent_items = RecentItems::default();
        self.client = None;
        self.state = SessionState::SignedOut { error };
        cx.notify();
    }

    /// Removes the credential kept for the next launch, off the UI thread since the keyring
    /// blocks.
    fn forget_credential(&self, cx: &App) {
        if let Some(store) = self.credential_store.clone() {
            cx.background_spawn(async move { forget_credential(store.as_ref()) })
                .detach();
        }
    }

    /// Ends the Session ClickUp refused, as it no longer accepts its credential: everything is
    /// dropped as when signing out, and the sign-in screen tells why. Nothing happens without a Session.
    pub fn end_refused(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, SessionState::SignedIn { .. }) {
            self.end(Some(SignInError::SessionEnded), cx);
        }
    }

    /// Takes in a failure of a request made with the Session, which ends it when it
    /// [`ends_session`].
    pub(super) fn take_in_failure(&mut self, error: &Error, cx: &mut Context<Self>) {
        if ends_session(error) {
            self.end_refused(cx);
        }
    }

    fn finish_sign_in(
        &mut self,
        result: Result<(AuthorizedUser, Client), SignInError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok((user, client)) => {
                // After authorizing in the browser, the user is still there: the app comes back
                // to the front.
                if self.state.signing_in_with() == Some(SignInMethod::OAuth) {
                    cx.activate(true);
                }
                self.client = Some(Arc::new(client));
                self.state = SessionState::SignedIn {
                    user,
                    overview: Overview::Loading,
                    selection: Box::default(),
                };
                self.load_overview(cx);
            }
            Err(error) => self.state = SessionState::SignedOut { error: Some(error) },
        }
        cx.notify();
    }

    /// Shows the Workspace `workspace_id` in the sidebar. Switching to another Workspace clears
    /// the selected List, and loads the content of the Spaces of the new one in place of what
    /// was loaded. Nothing happens until the overview has loaded.
    pub fn select_workspace(&mut self, workspace_id: &str, cx: &mut Context<Self>) {
        let SessionState::SignedIn {
            overview: Overview::Loaded(workspaces),
            selection,
            ..
        } = &mut self.state
        else {
            return;
        };
        if selection.select_workspace(workspace_id, workspaces) {
            self.load_space_contents(cx);
        }
        cx.notify();
    }

    /// Opens a List in the main area. Nothing happens without a Session.
    pub fn select_list(&mut self, list: SelectedList, cx: &mut Context<Self>) {
        self.open_list(list, None, cx);
    }

    /// Opens a List in the main area, then the drawer on its Task `task_id` once its Board view
    /// can show it. Nothing happens without a Session.
    pub fn open_task(&mut self, list: SelectedList, task_id: &str, cx: &mut Context<Self>) {
        self.open_list(list, Some(task_id), cx);
    }

    /// Where every List opens, however it was chosen, so that it counts as recent.
    fn open_list(&mut self, list: SelectedList, task_id: Option<&str>, cx: &mut Context<Self>) {
        if let Some(workspace_id) = self.shown_workspace_id() {
            self.recent_items.remember_list(&workspace_id, &list);
        }
        let SessionState::SignedIn { selection, .. } = &mut self.state else {
            return;
        };
        match task_id {
            Some(task_id) => selection.open_task(list, task_id),
            None => selection.select_list(list),
        }
        cx.emit(ListOpened);
        cx.notify();
    }

    /// Opens the Folder page of the Folder `folder_id` of the Space `space_id` in the main area,
    /// and expands its row in the sidebar. Nothing happens until the content of that Space has
    /// loaded, nor without a Session.
    pub fn open_folder(&mut self, space_id: &str, folder_id: &str, cx: &mut Context<Self>) {
        let Some(folder) = self.find_folder(space_id, folder_id) else {
            return;
        };
        let SessionState::SignedIn { selection, .. } = &mut self.state else {
            return;
        };
        selection.reveal(&SidebarRow::Folder {
            space_id: space_id.to_owned(),
            folder_id: folder_id.to_owned(),
        });
        selection.select_folder(folder);
        cx.emit(FolderOpened);
        cx.notify();
    }

    /// The Folder `folder_id` of the Space `space_id` of the Workspace shown, as the loaded
    /// content of that Space has it.
    fn find_folder(&self, space_id: &str, folder_id: &str) -> Option<SelectedFolder> {
        let spaces = self.shown_workspace()?.spaces.as_ref().ok()?;
        let space = spaces.iter().find(|space| space.id == space_id)?;
        let Some(SpaceContentState::Loaded(content)) = self.space_content(space_id) else {
            return None;
        };
        let folder = content
            .folders
            .iter()
            .find(|folder| folder.id == folder_id)?;
        Some(SelectedFolder {
            folder: folder.clone(),
            space_id: space.id.clone(),
            space_name: space.name.clone(),
        })
    }

    /// Notes that the drawer of the Task `task_id` opened, however it was opened, so that it
    /// counts as recent. Nothing shows the recent items until the Command palette opens and
    /// reads them: nothing is notified.
    pub fn remember_opened_task(&mut self, task_id: &str) {
        if let Some(workspace_id) = self.shown_workspace_id() {
            self.recent_items.remember_task(&workspace_id, task_id);
        }
    }

    /// The Task whose drawer was asked for with [`Self::open_task`], handed over once: to the
    /// Board view of the selected List.
    pub fn take_task_to_open(&mut self) -> Option<String> {
        match &mut self.state {
            SessionState::SignedIn { selection, .. } => selection.take_task_to_open(),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        }
    }

    /// Expands a collapsed Folder of the sidebar, or collapses an expanded one. The choice lasts
    /// as long as the Session, through a reload of the overview and a switch of Workspace.
    /// Nothing happens without a Session.
    pub fn toggle_folder(&mut self, folder_id: &str, cx: &mut Context<Self>) {
        if let SessionState::SignedIn { selection, .. } = &mut self.state {
            selection.toggle_folder(folder_id);
            cx.notify();
        }
    }

    /// Fetches the overview again. Nothing happens without a Session.
    ///
    /// The content of every Space is dropped, a load in flight included, and loaded again once
    /// the overview is: the Spaces may have changed, and their content is as old as the
    /// overview being replaced. The selection stays: a Workspace that is gone gives way to the
    /// first one.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.drop_space_contents();
        self.load_overview(cx);
        cx.notify();
    }

    fn load_overview(&mut self, cx: &mut Context<Self>) {
        let (SessionState::SignedIn { overview, .. }, Some(client)) =
            (&mut self.state, &self.client)
        else {
            return;
        };
        *overview = Overview::Loading;
        let client = Arc::clone(client);
        self.overview_task = Some(RuntimeBridge::load(
            async move { client.overview().await },
            Self::finish_overview,
            cx,
        ));
    }

    fn finish_overview(
        &mut self,
        result: Result<Vec<WorkspaceOverview>, Error>,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = &result {
            self.take_in_failure(error, cx);
        }
        // A Session that ended in the meantime has no overview to fill.
        let SessionState::SignedIn { overview, .. } = &mut self.state else {
            return;
        };
        *overview = match result {
            Ok(workspaces) => Overview::Loaded(workspaces),
            Err(error) => Overview::Failed(error),
        };
        self.load_space_contents(cx);
        cx.notify();
    }

    /// Expands a collapsed Space, or collapses an expanded one. Nothing happens without a
    /// Session.
    ///
    /// An expanded Space shows its content as far as it is loaded. Content still waiting for
    /// its turn in the background loads at once, and content that failed to load is tried
    /// again.
    pub fn toggle_space(&mut self, space_id: &str, cx: &mut Context<Self>) {
        let SessionState::SignedIn { selection, .. } = &mut self.state else {
            return;
        };
        selection.toggle_space(space_id);
        if selection.is_space_expanded(space_id) {
            self.load_space_content_now(space_id, cx);
        }
        cx.notify();
    }

    /// Shows `row` in the sidebar: what holds it is expanded, with its content loaded as for
    /// an expansion by hand, and the sidebar is told to scroll to it. Nothing happens without
    /// a Session.
    pub fn reveal(&mut self, row: SidebarRow, cx: &mut Context<Self>) {
        let SessionState::SignedIn { selection, .. } = &mut self.state else {
            return;
        };
        selection.reveal(&row);
        self.load_space_content_now(row.space_id(), cx);
        cx.emit(Revealed(row));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::services::MemoryStore;

    /// A ClickUp URL nothing answers at: the loads a test starts never come back.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";
    const CREDENTIAL: &str = "pk_81234_TESTPERSONALTOKEN";

    fn john_doe() -> AuthorizedUser {
        AuthorizedUser {
            id: "123".to_owned(),
            username: "John Doe".to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    /// A Session John Doe signed in to, its overview loading.
    fn signed_in_session(cx: &mut TestAppContext) -> Entity<Session> {
        signed_in_session_keeping_credential_in(MemoryStore::holding(None), cx)
    }

    /// A Session John Doe signed in to, its overview loading, that keeps its credential in
    /// `store`.
    fn signed_in_session_keeping_credential_in(
        store: Arc<MemoryStore>,
        cx: &mut TestAppContext,
    ) -> Entity<Session> {
        let session = session_keeping_credential_in(store, cx);
        session.update(cx, |session, cx| {
            session.finish_sign_in(Ok((john_doe(), silent_client())), cx);
        });
        session
    }

    /// A Session not signed in yet, that keeps its credential in `store`.
    fn session_keeping_credential_in(
        store: Arc<MemoryStore>,
        cx: &mut TestAppContext,
    ) -> Entity<Session> {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
        });
        cx.new(|_| silent_session().with_credential_store(store))
    }

    /// A Session whose requests reach a ClickUp that never answers.
    fn silent_session() -> Session {
        Session::new(None, Some(SILENT_CLICKUP_URL.to_owned()))
    }

    fn silent_client() -> Client {
        Client::with_personal_api_token(CREDENTIAL, Some(SILENT_CLICKUP_URL))
            .expect("the client builds")
    }

    fn is_signed_in(session: &Entity<Session>, cx: &mut TestAppContext) -> bool {
        session.read_with(cx, |session, _| {
            matches!(session.state(), SessionState::SignedIn { .. })
        })
    }

    fn has_ended(session: &Entity<Session>, cx: &mut TestAppContext) -> bool {
        session.read_with(cx, |session, _| {
            session.client().is_none()
                && matches!(
                    session.state(),
                    SessionState::SignedOut {
                        error: Some(SignInError::SessionEnded)
                    }
                )
        })
    }

    #[test]
    fn an_unauthorized_answer_to_the_overview_ends_the_session() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);

        session.update(&mut cx, |session, cx| {
            session.finish_overview(Err(Error::Unauthorized), cx);
        });

        assert!(has_ended(&session, &mut cx));
    }

    #[test]
    fn an_unauthorized_answer_to_the_content_of_a_space_ends_the_session() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);
        session.update(&mut cx, |session, cx| session.toggle_space("700", cx));

        session.update(&mut cx, |session, cx| {
            session.finish_space_content(("700".to_owned(), Err(Error::Unauthorized)), cx);
        });

        assert!(has_ended(&session, &mut cx));
    }

    #[test]
    fn a_refusal_told_by_another_view_ends_the_session() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);

        session.update(&mut cx, |session, cx| session.end_refused(cx));

        assert!(has_ended(&session, &mut cx));
    }

    #[test]
    fn a_failure_of_clickup_keeps_the_session() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);
        let failed = Error::Api {
            status: 502,
            message: None,
            code: None,
        };

        session.update(&mut cx, |session, cx| {
            session.finish_overview(Err(failed), cx);
        });

        let failed = session.read_with(&cx, |session, _| {
            matches!(
                session.state(),
                SessionState::SignedIn {
                    overview: Overview::Failed(_),
                    ..
                }
            )
        });
        assert!(failed);
    }

    #[test]
    fn signing_out_removes_the_credential_from_the_keyring() {
        let mut cx = TestAppContext::single();
        let store = MemoryStore::holding(Some(CREDENTIAL));
        let session = signed_in_session_keeping_credential_in(store.clone(), &mut cx);

        session.update(&mut cx, |session, cx| session.sign_out(cx));
        cx.run_until_parked();

        assert_eq!(store.credential(), None);
    }

    #[test]
    fn a_session_clickup_refuses_removes_the_credential_from_the_keyring() {
        let mut cx = TestAppContext::single();
        let store = MemoryStore::holding(Some(CREDENTIAL));
        let session = signed_in_session_keeping_credential_in(store.clone(), &mut cx);

        session.update(&mut cx, |session, cx| session.end_refused(cx));
        cx.run_until_parked();

        assert_eq!(store.credential(), None);
    }

    #[test]
    fn signing_out_with_an_unavailable_keyring_shows_the_sign_in_screen() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session_keeping_credential_in(MemoryStore::unavailable(), &mut cx);

        session.update(&mut cx, |session, cx| session.sign_out(cx));
        cx.run_until_parked();

        let signed_out = session.read_with(&cx, |session, _| {
            matches!(session.state(), SessionState::SignedOut { error: None })
        });
        assert!(signed_out);
    }

    #[test]
    fn restoring_waits_for_clickup_before_showing_the_sign_in_screen() {
        let mut cx = TestAppContext::single();
        let session =
            session_keeping_credential_in(MemoryStore::holding(Some(CREDENTIAL)), &mut cx);

        session.update(&mut cx, |session, cx| session.restore(cx));

        let restoring = session.read_with(&cx, |session, _| {
            session.state().signing_in_with() == Some(SignInMethod::StoredCredential)
        });
        assert!(restoring);
    }

    #[test]
    fn a_restored_session_opens_signed_in() {
        let mut cx = TestAppContext::single();
        let session =
            session_keeping_credential_in(MemoryStore::holding(Some(CREDENTIAL)), &mut cx);
        session.update(&mut cx, |session, cx| session.restore(cx));

        session.update(&mut cx, |session, cx| {
            session.finish_restore(Ok(Some((john_doe(), silent_client()))), cx);
        });

        assert!(is_signed_in(&session, &mut cx));
    }

    #[test]
    fn nothing_to_restore_shows_the_sign_in_screen() {
        let mut cx = TestAppContext::single();
        let session = session_keeping_credential_in(MemoryStore::holding(None), &mut cx);
        session.update(&mut cx, |session, cx| session.restore(cx));

        session.update(&mut cx, |session, cx| session.finish_restore(Ok(None), cx));

        let signed_out = session.read_with(&cx, |session, _| {
            matches!(session.state(), SessionState::SignedOut { error: None })
        });
        assert!(signed_out);
    }

    #[test]
    fn a_refused_restore_tells_that_the_session_ended() {
        let mut cx = TestAppContext::single();
        let session = session_keeping_credential_in(MemoryStore::holding(None), &mut cx);
        session.update(&mut cx, |session, cx| session.restore(cx));

        session.update(&mut cx, |session, cx| {
            session.finish_restore(Err(SignInError::SessionEnded), cx);
        });

        let ended = session.read_with(&cx, |session, _| {
            matches!(
                session.state().sign_in_error(),
                Some(SignInError::SessionEnded)
            )
        });
        assert!(ended);
    }

    #[test]
    fn a_session_without_a_keyring_restores_nothing() {
        let mut cx = TestAppContext::single();
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
        });
        let session = cx.new(|_| silent_session());

        session.update(&mut cx, |session, cx| session.restore(cx));

        let signed_out = session.read_with(&cx, |session, _| {
            matches!(session.state(), SessionState::SignedOut { error: None })
        });
        assert!(signed_out);
    }

    #[test]
    fn a_rate_limited_answer_keeps_the_session() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);

        session.update(&mut cx, |session, cx| {
            session.take_in_failure(&Error::RateLimited { reset_at: None }, cx);
        });

        let signed_in = session.read_with(&cx, |session, _| {
            matches!(session.state(), SessionState::SignedIn { .. })
        });
        assert!(signed_in);
    }
}
