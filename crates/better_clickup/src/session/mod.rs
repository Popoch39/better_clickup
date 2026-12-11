//! The Session: how a sign-in gets its credential, the one entity that owns the sign-in state,
//! and the states views read from it.

mod entity;
mod refusal;
mod restore;
mod selection;
mod sign_in;
mod state;

pub use entity::Session;
pub use refusal::ends_session;
pub use selection::{SelectedList, Selection};
pub use sign_in::{SignInError, SignInMethod};
pub use state::{Overview, SessionState, SpaceContentState};
