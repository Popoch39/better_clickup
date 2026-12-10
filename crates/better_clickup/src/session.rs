//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use std::collections::HashMap;
use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, OAuthApp, SpaceContent, WorkspaceOverview};
use gpui_kit::{Context, Task};

use crate::oauth_callback::{self, CallbackListener};
use crate::runtime_bridge::RuntimeBridge;
use crate::sign_in::{self, SignInError, SignInMethod};

/// Where the Session stands.
pub enum SessionState {
    /// No Session. `error` says why the last sign-in failed, when one did.
    SignedOut { error: Option<SignInError> },
    /// A credential is being obtained or validated with ClickUp. Through OAuth, the user is
    /// authorizing the OAuth App in the browser first.
    SigningIn { method: SignInMethod },
    /// ClickUp accepted the credential.
    SignedIn {
        user: AuthorizedUser,
        overview: Overview,
    },
}

impl SessionState {
    /// Whether a sign-in is under way.
    pub fn is_signing_in(&self) -> bool {
        self.signing_in_with().is_some()
    }

    /// How the sign-in under way gets its credential, when one is under way.
    pub fn signing_in_with(&self) -> Option<SignInMethod> {
        match self {
            Self::SigningIn { method } => Some(*method),
            Self::SignedOut { .. } | Self::SignedIn { .. } => None,
        }
    }

    /// Why the last sign-in failed, while no other one has started.
    pub fn sign_in_error(&self) -> Option<&SignInError> {
        match self {
            Self::SignedOut { error } => error.as_ref(),
            Self::SigningIn { .. } | Self::SignedIn { .. } => None,
        }
    }
}

/// Every Workspace of the Authorized User with its Spaces, as far as it is loaded.
pub enum Overview {
    Loading,
    /// One entry per Workspace, in the order ClickUp returns them.
    Loaded(Vec<WorkspaceOverview>),
    /// The Workspaces could not be listed.
    Failed(Error),
}

/// A Space the user expanded since the overview was last loaded.
pub struct OpenedSpace {
    /// Whether the Space currently shows its content. Collapsing keeps what was loaded.
    pub expanded: bool,
    pub content: SpaceContentState,
    /// The content load, kept so that forgetting the Space discards its result.
    _load_task: Task<()>,
}

/// The content of one Space, as far as it is loaded.
pub enum SpaceContentState {
    Loading,
    Loaded(SpaceContent),
    Failed(Error),
}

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
                let state = oauth_callback::random_state();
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
                };
                self.load_overview(cx);
            }
            Err(error) => self.state = SessionState::SignedOut { error: Some(error) },
        }
        cx.notify();
    }

    /// Fetches the overview again. Nothing happens without a Session.
    ///
    /// Every Space is collapsed and its content dropped, a load in flight included: the Spaces
    /// may have changed, and their content is as old as the overview being replaced.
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
