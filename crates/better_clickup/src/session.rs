//! The Session: the one owner of the sign-in state. Views read it and call its operations.

use clickup::{AuthorizedUser, Client, Error};
use gpui_kit::{Context, Task};

use crate::runtime_bridge::RuntimeBridge;

/// Where the Session stands.
pub enum SessionState {
    /// No Session. `error` says why the last sign-in failed, when one did.
    SignedOut { error: Option<Error> },
    /// A Personal API Token is being validated with ClickUp.
    SigningIn,
    /// ClickUp accepted the Personal API Token.
    SignedIn { user: AuthorizedUser },
}

pub struct Session {
    state: SessionState,
    /// Replaces the public ClickUp API root, for a simulated server.
    base_url: Option<String>,
    /// The sign-in in flight. A newer sign-in replaces it, which discards the older result.
    sign_in: Option<Task<()>>,
}

impl Session {
    pub fn new(base_url: Option<String>) -> Self {
        Self {
            state: SessionState::SignedOut { error: None },
            base_url,
            sign_in: None,
        }
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    /// Opens a Session with a Personal API Token, validated by fetching its Authorized User.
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
                self.sign_in = Some(RuntimeBridge::load(
                    async move { client.authorized_user().await },
                    Self::finish_sign_in,
                    cx,
                ));
            }
            Err(error) => self.state = SessionState::SignedOut { error: Some(error) },
        }
        cx.notify();
    }

    /// Ends the Session: the Authorized User, everything loaded for it and any sign-in in flight
    /// are dropped, and with them the last copy of the Personal API Token.
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.sign_in = None;
        self.state = SessionState::SignedOut { error: None };
        cx.notify();
    }

    fn finish_sign_in(&mut self, result: Result<AuthorizedUser, Error>, cx: &mut Context<Self>) {
        self.state = match result {
            Ok(user) => SessionState::SignedIn { user },
            Err(error) => SessionState::SignedOut { error: Some(error) },
        };
        cx.notify();
    }
}
