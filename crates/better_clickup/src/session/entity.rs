//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp, WorkspaceOverview};
use gpui_kit::{Context, EventEmitter, Task};

use super::background_budget::BackgroundBudget;
use super::recent_items::RecentItems;
use super::selection::{SelectedList, SidebarRow};
use super::sign_in::{self, SignInError, SignInMethod};
use super::space_loads::SpaceLoads;
use super::state::{Overview, SessionState};
use crate::services::{CallbackListener, RuntimeBridge, random_state};

pub struct Session {
    state: SessionState,
    /// The OAuth App users sign in through. Without one, there is no way to sign in.
    oauth_app: Option<Arc<OAuthApp>>,
    /// Replaces the public ClickUp API root, for a simulated server.
    base_url: Option<String>,
    /// The sign-in in flight. A newer sign-in replaces it, which discards the older result.
    sign_in_task: Option<Task<()>>,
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

impl Session {
    pub fn new(oauth_app: Option<OAuthApp>, base_url: Option<String>) -> Self {
        Self {
            state: SessionState::SignedOut { error: None },
            oauth_app: oauth_app.map(Arc::new),
            base_url,
            sign_in_task: None,
            client: None,
            overview_task: None,
            space_loads: SpaceLoads::default(),
            background: BackgroundBudget::default(),
            recent_items: RecentItems::default(),
        }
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

    /// Whether there is an OAuth App to sign in through.
    pub fn has_oauth_app(&self) -> bool {
        self.oauth_app.is_some()
    }

    /// Opens a Session through ClickUp OAuth: the authorization page opens in the browser, and
    /// once the user has authorized the OAuth App there, the Access Token ClickUp grants is
    /// validated by fetching its Authorized User. The overview then loads.
    ///
    /// Nothing happens without an OAuth App, or while a sign-in is under way.
    pub fn sign_in_with_oauth(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.oauth_app.clone() else {
            return;
        };
        if self.state.is_signing_in() {
            return;
        }
        match CallbackListener::bind() {
            Ok(listener) => {
                let state = random_state();
                cx.open_url(&app.authorization_url(&listener.redirect_uri(), &state));
                let work = sign_in::authorize(app, listener, state, self.base_url.clone());
                self.start_sign_in(SignInMethod::OAuth, work, cx);
            }
            Err(error) => {
                self.state = SessionState::SignedOut {
                    error: Some(SignInError::Listen(error)),
                }
            }
        }
        cx.notify();
    }

    /// Opens a Session with a Personal API Token, validated by fetching its Authorized User,
    /// then loads the overview.
    ///
    /// The token is trimmed, and an empty one counts as absent: nothing happens, as while a
    /// sign-in is under way.
    pub fn sign_in_with_token(&mut self, token: &str, cx: &mut Context<Self>) {
        let token = token.trim();
        if token.is_empty() || self.state.is_signing_in() {
            return;
        }
        let work = sign_in::check_personal_api_token(token.to_owned(), self.base_url.clone());
        self.start_sign_in(SignInMethod::PersonalApiToken, work, cx);
        cx.notify();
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
    /// for it and any request in flight are dropped, and with them the last copy of the Access
    /// Token.
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.sign_in_task = None;
        self.overview_task = None;
        self.drop_space_contents();
        self.background = BackgroundBudget::default();
        self.recent_items = RecentItems::default();
        self.client = None;
        self.state = SessionState::SignedOut { error: None };
        cx.notify();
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
        cx.notify();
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
