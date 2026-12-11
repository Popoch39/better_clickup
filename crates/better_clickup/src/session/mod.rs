//! The Session: how a sign-in gets its credential, the one entity that owns the sign-in state,
//! and the states views read from it.

mod entity;
mod recent_items;
mod selection;
mod sign_in;
mod space_contents;
mod state;

pub use entity::{Revealed, Session};
pub use selection::{SelectedList, Selection, SidebarRow};
pub use sign_in::{SignInError, SignInMethod};
pub use state::{Overview, SessionState, SpaceContentState};
