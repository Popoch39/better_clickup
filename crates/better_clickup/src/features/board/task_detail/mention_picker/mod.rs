//! The Mention picker of a composer: typing "@" opens it under the "@", on the popover surface of
//! the other pickers of the Task. It offers the members of the List and the User groups of the
//! Workspace, narrowed as the user types whatever the case and the accents; the arrow keys and
//! Enter pick, and so does the pointer; Escape closes it and keeps the text typed. A picked
//! Mention shows as a token in the composer, which Backspace removes as a whole, and is posted with
//! the Comment so that ClickUp notifies whom it names.

mod body;
mod choices;
mod panel;
mod typed;

pub use body::{body_of, content_of};
pub use choices::{Choice, Choices};
pub use panel::{MentionPanel, MentionPicked};
pub use typed::TypedMention;
