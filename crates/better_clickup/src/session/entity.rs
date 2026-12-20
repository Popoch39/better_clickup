//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use std::path::PathBuf;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp, WorkspaceOverview};
use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, Task};

use super::background_budget::BackgroundBudget;
use super::last_list::{LastList, LastListFile};
use super::last_watch::LastWatchFile;
use super::list_filters::{Filter, ListFilters};
use super::recent_items::RecentItems;
use super::refusal::ends_session;
use super::restore;
use super::selection::{SelectedFolder, SelectedList, SidebarRow, TaskToOpen};
use super::sign_in::{self, SignInError, SignInMethod};
use super::space_loads::SpaceLoads;
use super::state::{Overview, SessionState, SpaceContentState};
use super::user_group_reads::UserGroupReads;
use super::watch::LastWatch;
use super::watch_runner::{TaskInSight, WatchRunner};
use crate::inbox::Inbox;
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
    /// The watch for Notifications, from the first overview of the Session to its end.
    pub(super) watch: WatchRunner,
    /// Which Task the user is looking at, for the watch; told by the shell, and kept across
    /// Sessions as the shell is.
    pub(super) task_in_sight: Option<TaskInSight>,
    /// The User groups of the Authorized User, read once per Workspace shown in the Session.
    pub(super) user_group_reads: UserGroupReads,
    /// The Tasks and the Lists opened most recently in the Session, which end with it.
    recent_items: RecentItems,
    /// The Filter of each List opened in the Session, which end with it or as another Workspace
    /// shows.
    list_filters: ListFilters,
    /// Where the List opened last is kept for the next launch.
    last_list: LastListFile,
    /// The List an earlier launch kept, opened again as the user first goes to the Spaces in the
    /// next Session, unless a List or a Folder has opened before.
    list_to_reopen: Option<LastList>,
    /// Where the watch keeps when it last watched each Workspace, for the next launch.
    pub(super) last_watch: LastWatchFile,
    /// When an earlier launch last watched each Workspace, handed to the watch as it starts.
    pub(super) watched_before: LastWatch,
    /// Whether the Workspace of [`Self::list_to_reopen`] is still to show, as the first overview
    /// of the Session loads.
    workspace_to_reopen: bool,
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

/// The Inbox page was asked for, from the Command palette.
pub struct InboxOpened;

impl EventEmitter<InboxOpened> for Session {}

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
            watch: WatchRunner::default(),
            task_in_sight: None,
            user_group_reads: UserGroupReads::default(),
            recent_items: RecentItems::default(),
            list_filters: ListFilters::default(),
            last_list: LastListFile::default(),
            list_to_reopen: None,
            last_watch: LastWatchFile::default(),
            watched_before: LastWatch::default(),
            workspace_to_reopen: false,
        }
    }

    /// Keeps the credential in `store` across launches: a sign-in saves it there, signing out or
    /// a credential ClickUp refuses removes it, and [`Session::restore`] reads it.
    pub fn with_credential_store(mut self, store: Arc<dyn CredentialStore>) -> Self {
        self.credential_store = Some(store);
        self
    }

    /// Keeps the List opened last in `file` across launches: the Workspace of the List it kept
    /// shows once the overview of the Session loads, and the List opens as the user goes to the
    /// Spaces. The Session ending deletes it.
    pub fn with_last_list_file(mut self, file: PathBuf) -> Self {
        self.last_list = LastListFile::at(file);
        self.list_to_reopen = self.last_list.read();
        self.workspace_to_reopen = self.list_to_reopen.is_some();
        self
    }

    /// Keeps in `file` when the watch last watched each Workspace, across launches, and catches
    /// up from then on the Notifications missed once the overview of the Session loads. The
    /// Session ending deletes it.
    pub fn with_last_watch_file(mut self, file: PathBuf) -> Self {
        self.last_watch = LastWatchFile::at(file);
        self.watched_before = self.last_watch.read();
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
    pub(super) fn shown_workspace_id(&self) -> Option<String> {
        self.shown_workspace()
            .map(|shown| shown.workspace.id.clone())
    }

    /// The name of the Space `space_id` of the Workspace shown; none while its Spaces have not
    /// loaded, or when they do not list it.
    pub fn space_name(&self, space_id: &str) -> Option<&str> {
        self.shown_workspace()?
            .spaces
            .as_ref()
            .ok()?
            .iter()
            .find(|space| space.id == space_id)
            .map(|space| space.name.as_str())
    }

    /// The Tasks and the Lists opened most recently in the Session, however they were opened.
    pub fn recent_items(&self) -> &RecentItems {
        &self.recent_items
    }

    /// The Filter of the List `list_id`, which both its views read: as it was left in the
    /// Session, or empty for a List not opened yet.
    pub fn list_filter(&mut self, list_id: &str, cx: &mut Context<Self>) -> Entity<Filter> {
        self.list_filters.of(list_id, cx)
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
        self.watch = WatchRunner::default();
        self.user_group_reads = UserGroupReads::default();
        self.recent_items = RecentItems::default();
        self.list_filters = ListFilters::default();
        self.list_to_reopen = None;
        self.workspace_to_reopen = false;
        self.last_list.forget(cx);
        self.watched_before = LastWatch::default();
        self.last_watch.forget(cx);
        Inbox::global(cx).update(cx, |inbox, cx| inbox.forget(cx));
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
            self.list_filters = ListFilters::default();
            self.load_space_contents(cx);
            self.read_user_groups(cx);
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
        self.open_list(list, Some(TaskToOpen::task(task_id)), cx);
    }

    /// Opens a List in the main area, then the Task `task` asks for, with its Comment in view,
    /// as [`Self::open_task`] does. Nothing happens without a Session.
    pub fn open_comment(&mut self, list: SelectedList, task: TaskToOpen, cx: &mut Context<Self>) {
        self.open_list(list, Some(task), cx);
    }

    /// Where every List the user chooses opens, so that the next launch opens it again.
    fn open_list(&mut self, list: SelectedList, task: Option<TaskToOpen>, cx: &mut Context<Self>) {
        // The List the user opens stands in for the one an earlier launch kept.
        self.list_to_reopen = None;
        if let Some(workspace_id) = self.shown_workspace_id() {
            let last = LastList {
                workspace_id,
                list: list.clone(),
            };
            self.last_list.keep(&last, cx);
        }
        if self.show_list(list, task) {
            cx.emit(ListOpened);
            cx.notify();
        }
    }

    /// Selects `list` in the main area, with its Task `task` to open, so that it counts as
    /// recent. Tells whether it is selected: not without a Session.
    fn show_list(&mut self, list: SelectedList, task: Option<TaskToOpen>) -> bool {
        if let Some(workspace_id) = self.shown_workspace_id() {
            self.recent_items.remember_list(&workspace_id, &list);
        }
        let SessionState::SignedIn { selection, .. } = &mut self.state else {
            return false;
        };
        selection.open(list, task);
        true
    }

    /// Opens the List an earlier launch kept, as the user goes to the Spaces: only the first
    /// time, before any List or Folder has opened in the Session, and only while the Workspace
    /// shown is the one it was opened in. Otherwise the Spaces show what is open, or invite to
    /// pick a List. Nothing happens until the overview has loaded.
    pub fn reopen_last_list(&mut self, cx: &mut Context<Self>) {
        let Some(shown_workspace_id) = self.shown_workspace_id() else {
            return;
        };
        let Some(last) = self.list_to_reopen.take() else {
            return;
        };
        if last.workspace_id == shown_workspace_id && self.show_list(last.list, None) {
            cx.emit(ListOpened);
            cx.notify();
        }
    }

    /// Shows the Workspace of the List an earlier launch kept, once the overview has loaded:
    /// only with the first overview of the Session, and only while that Workspace is listed. The
    /// List itself waits for the user to go to the Spaces, so that the app opens on Home.
    fn show_workspace_of_last_list(&mut self) {
        let SessionState::SignedIn {
            overview: Overview::Loaded(workspaces),
            selection,
            ..
        } = &mut self.state
        else {
            return;
        };
        if !std::mem::take(&mut self.workspace_to_reopen) {
            return;
        }
        let Some(last) = &self.list_to_reopen else {
            return;
        };
        let listed = workspaces
            .iter()
            .any(|overview| overview.workspace.id == last.workspace_id);
        if listed {
            selection.select_workspace(&last.workspace_id, workspaces);
        } else {
            self.list_to_reopen = None;
        }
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
        // The Folder the user opens stands in for the List an earlier launch kept.
        self.list_to_reopen = None;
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

    /// Shows the Inbox page in the main area. Nothing happens without a Session.
    pub fn open_inbox(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, SessionState::SignedIn { .. }) {
            cx.emit(InboxOpened);
        }
    }

    /// Notes that the drawer of the Task `task_id` opened, however it was opened, so that it
    /// counts as recent. Nothing shows the recent items until the Command palette opens and
    /// reads them: nothing is notified.
    pub fn remember_opened_task(&mut self, task_id: &str) {
        if let Some(workspace_id) = self.shown_workspace_id() {
            self.recent_items.remember_task(&workspace_id, task_id);
        }
    }

    /// The Task whose drawer was asked for with [`Self::open_task`] or [`Self::open_comment`],
    /// handed over once: to the Board view of the selected List.
    pub fn take_task_to_open(&mut self) -> Option<TaskToOpen> {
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
        self.show_workspace_of_last_list();
        self.load_space_contents(cx);
        self.watch_workspaces(cx);
        self.read_user_groups(cx);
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
    use std::path::Path;

    use clickup::{List, Workspace};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::inbox::fixtures::mention;
    use crate::services::{MemoryStore, TestFolder};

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

    fn workspace(id: &str) -> WorkspaceOverview {
        WorkspaceOverview {
            workspace: Workspace {
                id: id.to_owned(),
                name: format!("Workspace {id}"),
                color: None,
                avatar_url: None,
            },
            spaces: Ok(Vec::new()),
        }
    }

    fn selected(list_id: &str) -> SelectedList {
        SelectedList {
            list: List {
                id: list_id.to_owned(),
                name: format!("List {list_id}"),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: None,
        }
    }

    /// A launch whose Session John Doe signed in to, its overview loading, that keeps the List
    /// opened last in `file`.
    fn launch_keeping_last_list_in(file: PathBuf, cx: &mut TestAppContext) -> Entity<Session> {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
        });
        let session = cx.new(|_| silent_session().with_last_list_file(file));
        session.update(cx, |session, cx| {
            session.finish_sign_in(Ok((john_doe(), silent_client())), cx);
        });
        session
    }

    fn load_overview_of(session: &Entity<Session>, workspaces: &[&str], cx: &mut TestAppContext) {
        let workspaces = workspaces.iter().map(|id| workspace(id)).collect();
        session.update(cx, |session, cx| {
            session.finish_overview(Ok(workspaces), cx)
        });
    }

    /// The search of the Filter of the List `list_id`, as the Session hands it to its views.
    fn search_of(session: &Entity<Session>, list_id: &str, cx: &mut TestAppContext) -> String {
        let filter = session.update(cx, |session, cx| session.list_filter(list_id, cx));
        filter.read_with(cx, |filter, _| filter.search().to_owned())
    }

    /// Types `search` in the search of the List `list_id`.
    fn search_in(session: &Entity<Session>, list_id: &str, search: &str, cx: &mut TestAppContext) {
        let filter = session.update(cx, |session, cx| session.list_filter(list_id, cx));
        filter.update(cx, |filter, _| filter.set_search(search));
    }

    #[test]
    fn signing_out_drops_the_filter_of_every_list() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);
        search_in(&session, "900", "week", &mut cx);

        session.update(&mut cx, |session, cx| session.sign_out(cx));
        session.update(&mut cx, |session, cx| {
            session.finish_sign_in(Ok((john_doe(), silent_client())), cx);
        });

        assert_eq!(search_of(&session, "900", &mut cx), "");
    }

    #[test]
    fn showing_another_workspace_drops_the_filter_of_every_list() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);
        load_overview_of(&session, &["333", "444"], &mut cx);
        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));
        search_in(&session, "900", "week", &mut cx);

        session.update(&mut cx, |session, cx| session.select_workspace("444", cx));
        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));

        assert_eq!(search_of(&session, "900", &mut cx), "");
    }

    #[test]
    fn showing_the_workspace_already_shown_keeps_every_filter() {
        let mut cx = TestAppContext::single();
        let session = signed_in_session(&mut cx);
        load_overview_of(&session, &["333", "444"], &mut cx);
        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));
        search_in(&session, "900", "week", &mut cx);

        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));

        assert_eq!(search_of(&session, "900", &mut cx), "week");
    }

    fn selected_list_id(session: &Entity<Session>, cx: &mut TestAppContext) -> Option<String> {
        session.read_with(cx, |session, _| match session.state() {
            SessionState::SignedIn { selection, .. } => selection
                .selected_list()
                .map(|selected| selected.list.id.clone()),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        })
    }

    fn shown_workspace_id(session: &Entity<Session>, cx: &mut TestAppContext) -> Option<String> {
        session.read_with(cx, |session, _| session.shown_workspace_id())
    }

    /// A launch that opened the List `list_id` in the Workspace `workspace_id` among
    /// `workspaces`, kept in `file`.
    fn open_list_in_an_earlier_launch(
        file: &Path,
        workspaces: &[&str],
        workspace_id: &str,
        list_id: &str,
    ) {
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file.to_owned(), &mut cx);
        load_overview_of(&session, workspaces, &mut cx);
        session.update(&mut cx, |session, cx| {
            session.select_workspace(workspace_id, cx);
            session.select_list(selected(list_id), cx);
        });
        cx.run_until_parked();
    }

    /// The user goes to the Spaces from the rail.
    fn go_to_spaces(session: &Entity<Session>, cx: &mut TestAppContext) {
        session.update(cx, |session, cx| session.reopen_last_list(cx));
    }

    #[test]
    fn the_next_launch_leaves_the_list_opened_last_closed() {
        let folder = TestFolder::new("session-launch-leaves-last-list");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333"], "333", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);

        load_overview_of(&session, &["333"], &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx), None);
    }

    #[test]
    fn going_to_the_spaces_opens_the_list_opened_last() {
        let folder = TestFolder::new("session-spaces-reopen-last-list");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333"], "333", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        load_overview_of(&session, &["333"], &mut cx);

        go_to_spaces(&session, &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx).as_deref(), Some("901"));
    }

    #[test]
    fn the_next_launch_shows_the_workspace_of_the_list_opened_last() {
        let folder = TestFolder::new("session-reopens-workspace-of-last-list");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333", "444"], "444", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);

        load_overview_of(&session, &["333", "444"], &mut cx);

        assert_eq!(
            shown_workspace_id(&session, &mut cx).as_deref(),
            Some("444")
        );
    }

    #[test]
    fn going_to_the_spaces_without_a_list_kept_opens_none() {
        let folder = TestFolder::new("session-spaces-no-last-list");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(folder.path().join("last_list.json"), &mut cx);
        load_overview_of(&session, &["333"], &mut cx);

        go_to_spaces(&session, &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx), None);
    }

    #[test]
    fn a_list_of_a_workspace_no_longer_listed_is_not_opened() {
        let folder = TestFolder::new("session-last-list-workspace-gone");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333", "444"], "444", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        load_overview_of(&session, &["333"], &mut cx);

        go_to_spaces(&session, &mut cx);

        assert_eq!(
            shown_workspace_id(&session, &mut cx).as_deref(),
            Some("333")
        );
        assert_eq!(selected_list_id(&session, &mut cx), None);
    }

    #[test]
    fn the_list_opened_last_waits_for_an_overview_that_loads() {
        let folder = TestFolder::new("session-last-list-after-failed-overview");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333", "444"], "444", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        session.update(&mut cx, |session, cx| {
            let failed = Error::Api {
                status: 502,
                message: None,
                code: None,
            };
            session.finish_overview(Err(failed), cx);
        });
        go_to_spaces(&session, &mut cx);
        load_overview_of(&session, &["333", "444"], &mut cx);

        go_to_spaces(&session, &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx).as_deref(), Some("901"));
    }

    #[test]
    fn a_reload_of_the_overview_keeps_the_workspace_the_user_chose() {
        let folder = TestFolder::new("session-last-list-workspace-once");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333", "444"], "444", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        load_overview_of(&session, &["333", "444"], &mut cx);
        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));

        load_overview_of(&session, &["333", "444"], &mut cx);

        assert_eq!(
            shown_workspace_id(&session, &mut cx).as_deref(),
            Some("333")
        );
    }

    #[test]
    fn going_to_the_spaces_in_another_workspace_does_not_open_the_list_opened_last() {
        let folder = TestFolder::new("session-last-list-other-workspace");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333", "444"], "444", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        load_overview_of(&session, &["333", "444"], &mut cx);
        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));

        go_to_spaces(&session, &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx), None);
    }

    #[test]
    fn only_the_first_going_to_the_spaces_opens_the_list_opened_last() {
        let folder = TestFolder::new("session-last-list-once");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333", "444"], "333", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        load_overview_of(&session, &["333", "444"], &mut cx);
        go_to_spaces(&session, &mut cx);
        // Switching Workspace closes the List.
        session.update(&mut cx, |session, cx| session.select_workspace("444", cx));
        session.update(&mut cx, |session, cx| session.select_workspace("333", cx));

        go_to_spaces(&session, &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx), None);
    }

    /// Whether the Inbox holds the Notification of the Comment `comment_id` read; none when it
    /// does not hold it.
    fn read_in_inbox(comment_id: &str, cx: &mut TestAppContext) -> Option<bool> {
        cx.update(|cx| {
            Inbox::global(cx)
                .read(cx)
                .entries()
                .iter()
                .find(|entry| entry.notification.comment_id == comment_id)
                .map(|entry| entry.read)
        })
    }

    #[test]
    fn opening_a_notification_opens_its_task_at_the_comment_and_marks_it_read() {
        let folder = TestFolder::new("session-opens-notification");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(folder.path().join("last_list.json"), &mut cx);
        load_overview_of(&session, &["333"], &mut cx);
        cx.update(|cx| {
            let inbox = Inbox::global(cx);
            inbox.update(cx, |inbox, cx| inbox.add(mention("c1", now_secs()), cx));
        });

        session.update(&mut cx, |session, cx| session.open_notification("c1", cx));

        let to_open = session.update(&mut cx, |session, _| session.take_task_to_open());
        assert_eq!(
            to_open,
            Some(TaskToOpen {
                task_id: "9hx".to_owned(),
                comment_id: Some("c1".to_owned()),
                thread_id: None,
            })
        );
        assert_eq!(read_in_inbox("c1", &mut cx), Some(true));
    }

    #[test]
    fn signing_out_empties_the_inbox() {
        let folder = TestFolder::new("session-sign-out-empties-inbox");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(folder.path().join("last_list.json"), &mut cx);
        cx.update(|cx| {
            let inbox = Inbox::global(cx);
            inbox.update(cx, |inbox, cx| inbox.add(mention("c1", now_secs()), cx));
        });

        session.update(&mut cx, |session, cx| session.sign_out(cx));

        assert_eq!(read_in_inbox("c1", &mut cx), None);
    }

    /// The seconds since the Unix epoch now: a Notification this recent is kept.
    fn now_secs() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    }

    #[test]
    fn a_list_opened_in_the_session_stands_in_for_the_list_opened_last() {
        let folder = TestFolder::new("session-opened-list-stands-in");
        let file = folder.path().join("last_list.json");
        open_list_in_an_earlier_launch(&file, &["333"], "333", "901");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut cx);
        load_overview_of(&session, &["333"], &mut cx);
        session.update(&mut cx, |session, cx| {
            session.select_list(selected("902"), cx)
        });

        go_to_spaces(&session, &mut cx);

        assert_eq!(selected_list_id(&session, &mut cx).as_deref(), Some("902"));
    }

    #[test]
    fn signing_out_forgets_the_list_opened_last() {
        let folder = TestFolder::new("session-sign-out-forgets-last-list");
        let file = folder.path().join("last_list.json");
        let mut cx = TestAppContext::single();
        let session = launch_keeping_last_list_in(file.clone(), &mut cx);
        load_overview_of(&session, &["333"], &mut cx);
        session.update(&mut cx, |session, cx| {
            session.select_list(selected("901"), cx);
            session.sign_out(cx);
        });
        cx.run_until_parked();
        let mut next_launch = TestAppContext::single();
        let session = launch_keeping_last_list_in(file, &mut next_launch);

        load_overview_of(&session, &["333"], &mut next_launch);
        go_to_spaces(&session, &mut next_launch);

        assert_eq!(selected_list_id(&session, &mut next_launch), None);
    }

    /// When the Workspaces were last watched, as the next launch finds it in `file`.
    fn last_watched_in(file: PathBuf) -> Vec<String> {
        let mut workspace_ids: Vec<String> =
            LastWatchFile::at(file).read().watched.into_keys().collect();
        workspace_ids.sort();
        workspace_ids
    }

    /// A launch keeping the times of the last watch in `file`, whose overview of the Workspace
    /// "333" loaded.
    fn launch_watching_333(file: PathBuf, cx: &mut TestAppContext) -> Entity<Session> {
        cx.update(|cx| {
            RuntimeBridge::new()
                .expect("the runtime starts")
                .install(cx);
        });
        let session = cx.new(|_| silent_session().with_last_watch_file(file));
        session.update(cx, |session, cx| {
            session.finish_sign_in(Ok((john_doe(), silent_client())), cx);
        });
        load_overview_of(&session, &["333"], cx);
        cx.run_until_parked();
        session
    }

    #[test]
    fn the_launch_keeps_when_it_watched_each_workspace() {
        let folder = TestFolder::new("session-keeps-last-watch");
        let file = folder.path().join("last_watch.json");
        let mut cx = TestAppContext::single();

        launch_watching_333(file.clone(), &mut cx);

        assert_eq!(last_watched_in(file), vec!["333".to_owned()]);
    }

    #[test]
    fn signing_out_forgets_when_the_workspaces_were_last_watched() {
        let folder = TestFolder::new("session-sign-out-forgets-last-watch");
        let file = folder.path().join("last_watch.json");
        let mut cx = TestAppContext::single();
        let session = launch_watching_333(file.clone(), &mut cx);

        session.update(&mut cx, |session, cx| session.sign_out(cx));
        cx.run_until_parked();

        assert_eq!(last_watched_in(file), Vec::<String>::new());
    }
}
