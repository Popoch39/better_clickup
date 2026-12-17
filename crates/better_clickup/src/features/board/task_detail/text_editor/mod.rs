//! Editing the name and the description of the Task the drawer or the sheet shows, in place: a
//! click turns the text into a field; Enter in the name, Cmd/Ctrl+Enter in the description, or a
//! click elsewhere saves it, and Escape gives it up.

mod description;
mod editor;
mod surface;
mod title;

#[cfg(test)]
pub use description::DESCRIPTION_SELECTOR;
pub use description::EditableDescription;
pub use editor::{TaskText, TaskTextEditor, bind_task_text_editor_keys};
pub use surface::TextLook;
pub use title::EditableTitle;
#[cfg(test)]
pub use title::TITLE_SELECTOR;
