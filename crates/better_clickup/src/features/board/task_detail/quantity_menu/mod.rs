//! The popover that sets a quantity of a Task typed in a field: its time estimate, or its Sprint
//! points. Enter saves what was typed, which must read, and closes; Clear empties the quantity;
//! Escape gives up.

mod menu;
mod panel;
mod quantity;

pub use menu::QuantityMenu;
pub use quantity::Quantity;
