//! Changing the Custom Fields of a Task, as ClickUp does, from the drawer and the sheet: a
//! dropdown or labels open a menu of their options, each a badge in its colour, which a field
//! narrows down; a text, a number or an amount opens a panel to type it in; a checkbox ticks at a
//! click.

mod choice_panel;
mod choice_rows;
mod choices;
mod editor;
mod keys;
mod text_panel;

pub use editor::FieldEditor;
pub use keys::bind_field_menu_keys;
