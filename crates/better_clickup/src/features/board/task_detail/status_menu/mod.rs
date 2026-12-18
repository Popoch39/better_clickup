//! The status menu of a Task, as ClickUp has it: opened from the check at the start of a List
//! row. The Statuses of the List are listed in the groups ClickUp sorts them into, not started,
//! active, done and closed; a field narrows them down, the arrows and Enter pick one, and a pick
//! moves the Task at once and closes the menu.

mod choices;
mod keys;
mod menu;
mod panel;
mod rows;

pub use keys::bind_status_menu_keys;
pub use menu::StatusMenu;
