//! The date picker of a Task: a chip with its start and due date that opens a calendar to change
//! them, one or both, with the mouse or the keyboard.

mod calendar;
mod day_cell;
mod day_range;
mod footer;
mod instants;
mod keys;
mod labels;
mod month;
mod panel;
mod picker;
mod quick_picks;
mod slots;
mod surface;

pub use keys::bind_date_picker_keys;
pub use picker::DatesPicker;
