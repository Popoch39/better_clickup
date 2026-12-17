//! The tag menu of a Task, as ClickUp has it: opened from the tag chip of the drawer and the sheet.
//! A field narrows the tags of the Space down, those of the Task listed first; a click or Enter
//! gives the Task a tag, or takes it off, and the menu stays open for the next one.

mod keys;
mod menu;
mod panel;
mod rows;
mod shown;

pub use keys::bind_tag_menu_keys;
pub use menu::TagMenu;
