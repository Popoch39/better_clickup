//! The sheet a new Task is filled in on before it is created, from the dock, the List view or
//! the N key: its name, its description, and the chips of its Status, priority, dates and
//! assignees.

mod chips;
mod parts;
mod view;

pub use view::{NewTaskSheet, bind_new_task_sheet_keys};
