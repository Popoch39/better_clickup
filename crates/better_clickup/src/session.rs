//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use std::sync::Arc;

use clickup::{AuthorizedUser, Client, Error, WorkspaceOverview};
use gpui_kit::{Context, Task};

use crate::runtime_bridge::RuntimeBridge;

/// Where the Session stands.
pub enum SessionState {
    /// No Session. `error` says why the last sign-in failed, when one did.
    SignedOut { error: Option<Error> },
    /// A Personal API Token is being validated with ClickUp.
    SigningIn,
    /// ClickUp accepted the Personal API Token.
    SignedIn {
        user: AuthorizedUser,
        overview: Overview,
    },
}

impl SessionState {
    /// Whether a Personal API Token is being validated.
    pub fn is_signing_in(&self) -> bool {
        matches!(self, Self::SigningIn)
    }

    /// Why the last sign-in failed, while no other one has started.
    pub fn sign_in_error(&self) -> Option<&Error> {
        match self {
            Self::SignedOut { error } => error.as_ref(),
            Self::SigningIn | Self::SignedIn { .. } => None,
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

pub struct Session {
    state: SessionState,
    /// Replaces the public ClickUp API root, for a simulated server.
    base_url: Option<String>,
    /// The sign-in in flight. A newer sign-in replaces it, which discards the older result.
    sign_in_task: Option<Task<()>>,
    /// The client of the open Session, kept to load the overview.
    client: Option<Arc<Client>>,
    /// The overview load in flight. A newer load replaces it, which discards the older result.
    overview_task: Option<Task<()>>,
}

impl Session {
    pub fn new(base_url: Option<String>) -> Self {
        Self {
            state: SessionState::SignedOut { error: None },
            base_url,
            sign_in_task: None,
            client: None,
            overview_task: None,
        }
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    /// Opens a Session with a Personal API Token, validated by fetching its Authorized User,
    /// then loads the overview.
    ///
    /// The token is trimmed, and an empty one counts as absent: nothing happens.
    pub fn sign_in(&mut self, token: &str, cx: &mut Context<Self>) {
        let token = token.trim();
        if token.is_empty() {
            return;
        }
        match Client::new(token, self.base_url.as_deref()) {
            Ok(client) => {
                self.state = SessionState::SigningIn;
                self.sign_in_task = Some(RuntimeBridge::load(
                    async move {
                        let user = client.authorized_user().await?;
                        Ok((user, client))
                    },
                    Self::finish_sign_in,
                    cx,
                ));
            }
            Err(error) => self.state = SessionState::SignedOut { error: Some(error) },
        }
        cx.notify();
    }

    /// Ends the Session: the Authorized User, everything loaded for it and any request in flight
    /// are dropped, and with them the last copy of the Personal API Token.
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.sign_in_task = None;
        self.overview_task = None;
        self.client = None;
        self.state = SessionState::SignedOut { error: None };
        cx.notify();
    }

    fn finish_sign_in(
        &mut self,
        result: Result<(AuthorizedUser, Client), Error>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok((user, client)) => {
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
    pub fn reload(&mut self, cx: &mut Context<Self>) {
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
}
