//! Where the Session stands and what it has loaded: the states views read.

use clickup::{AuthorizedUser, Error, SpaceContent, WorkspaceOverview};
use gpui_kit::Task;

use super::selection::Selection;
use super::sign_in::{SignInError, SignInMethod};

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
        /// What the user picked in the shell. Signing out drops it with the rest.
        selection: Selection,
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
    pub(super) _load_task: Task<()>,
}

/// The content of one Space, as far as it is loaded.
pub enum SpaceContentState {
    Loading,
    Loaded(SpaceContent),
    Failed(Error),
}
