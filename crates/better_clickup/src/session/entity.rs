//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use std::collections::HashMap;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp, SpaceContent, WorkspaceOverview};
use gpui_kit::{Context, Task};

use super::selection::{SelectedList, Selection};
use super::sign_in::{self, SignInError, SignInMethod};
use super::state::{OpenedSpace, Overview, SessionState, SpaceContentState};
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
    /// The Spaces expanded at least once, by identifier. Their content is loaded on the first
    /// expansion and kept until the overview is reloaded or the Session ends.
    opened_spaces: HashMap<String, OpenedSpace>,
}

impl Session {
    pub fn new(oauth_app: Option<OAuthApp>, base_url: Option<String>) -> Self {
        Self {
            state: SessionState::SignedOut { error: None },
            oauth_app: oauth_app.map(Arc::new),
            base_url,
            sign_in_task: None,
            client: None,
            overview_task: None,
            opened_spaces: HashMap::new(),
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
        self.opened_spaces.clear();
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
                    selection: Selection::default(),
                };
                self.load_overview(cx);
            }
            Err(error) => self.state = SessionState::SignedOut { error: Some(error) },
        }
        cx.notify();
    }

    /// Shows the Workspace `workspace_id` in the sidebar. Switching to another Workspace clears
    /// the selected List. Nothing happens until the overview has loaded.
    pub fn select_workspace(&mut self, workspace_id: &str, cx: &mut Context<Self>) {
        if let SessionState::SignedIn {
            overview: Overview::Loaded(workspaces),
            selection,
            ..
        } = &mut self.state
        {
            selection.select_workspace(workspace_id, workspaces);
            cx.notify();
        }
    }

    /// Opens a List in the main area. Nothing happens without a Session.
    pub fn select_list(&mut self, list: SelectedList, cx: &mut Context<Self>) {
        if let SessionState::SignedIn { selection, .. } = &mut self.state {
            selection.select_list(list);
            cx.notify();
        }
    }

    /// Opens a List in the main area, then the drawer on its Task `task_id` once its Board view
    /// can show it. Nothing happens without a Session.
    pub fn open_task(&mut self, list: SelectedList, task_id: &str, cx: &mut Context<Self>) {
        if let SessionState::SignedIn { selection, .. } = &mut self.state {
            selection.open_task(list, task_id);
            cx.notify();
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
    /// Every Space is collapsed and its content dropped, a load in flight included: the Spaces
    /// may have changed, and their content is as old as the overview being replaced. The
    /// selection stays: a Workspace that is gone gives way to the first one.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.opened_spaces.clear();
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
        if let SessionState::SignedIn { overview, .. } = &mut self.state {
            *overview = match result {
                Ok(workspaces) => Overview::Loaded(workspaces),
                Err(error) => Overview::Failed(error),
            };
            cx.notify();
        }
    }

    /// The Space of this identifier, when the user expanded it since the overview was loaded.
    pub fn opened_space(&self, space_id: &str) -> Option<&OpenedSpace> {
        self.opened_spaces.get(space_id)
    }

    /// Expands a collapsed Space, or collapses an expanded one. Nothing happens without a
    /// Session.
    ///
    /// The content is loaded on the first expansion. A later expansion shows what was loaded,
    /// unless the load failed: it is then tried again.
    pub fn toggle_space(&mut self, space_id: &str, cx: &mut Context<Self>) {
        let Some(client) = &self.client else {
            return;
        };
        match self.opened_spaces.get_mut(space_id) {
            Some(space) => {
                space.expanded = !space.expanded;
                if space.expanded && matches!(space.content, SpaceContentState::Failed(_)) {
                    space.content = SpaceContentState::Loading;
                    space._load_task = Self::load_space_content(client, space_id, cx);
                }
            }
            None => {
                let space = OpenedSpace {
                    expanded: true,
                    content: SpaceContentState::Loading,
                    _load_task: Self::load_space_content(client, space_id, cx),
                };
                self.opened_spaces.insert(space_id.to_owned(), space);
            }
        }
        cx.notify();
    }

    fn load_space_content(
        client: &Arc<Client>,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let client = Arc::clone(client);
        let space_id = space_id.to_owned();
        RuntimeBridge::load(
            async move {
                let content = client.space_content(&space_id).await;
                (space_id, content)
            },
            Self::finish_space_content,
            cx,
        )
    }

    fn finish_space_content(
        &mut self,
        (space_id, result): (String, Result<SpaceContent, Error>),
        cx: &mut Context<Self>,
    ) {
        // A Space collapsed in the meantime still gets its content, ready for the next
        // expansion.
        if let Some(space) = self.opened_spaces.get_mut(&space_id) {
            space.content = match result {
                Ok(content) => SpaceContentState::Loaded(content),
                Err(error) => SpaceContentState::Failed(error),
            };
            cx.notify();
        }
    }
}
