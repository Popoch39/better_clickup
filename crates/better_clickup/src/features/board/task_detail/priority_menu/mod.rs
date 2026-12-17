//! The priority menu of a Task, as ClickUp has it: opened from the priority chip of the drawer and
//! the sheet, the priority of a card or the flag of a List row. A field narrows the levels down,
//! the arrows and Enter pick one, and each level has its own shortcut while the menu is open.

mod choices;
mod keys;
mod menu;
mod panel;
mod rows;
mod trigger;

pub use keys::bind_priority_menu_keys;
pub use menu::PriorityMenu;
pub use trigger::{PriorityTrigger, TriggerLook};
