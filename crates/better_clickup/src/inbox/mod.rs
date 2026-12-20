//! The Inbox: every Notification the watch found, kept on this computer across launches, with
//! what the user read. It is the app's own, not synchronised with ClickUp's Inbox, and it is
//! forgotten as the Session ends, since what it holds was read with the Session.
//!
//! `entries` is what it holds and how that changes, and `file` how it is kept, both without
//! gpui; `entity` is the one entity the app reads and changes it through.

mod entity;
mod entries;
mod file;

pub use entity::Inbox;
pub use entries::InboxEntry;
#[cfg(test)]
pub(crate) use entries::fixtures;
