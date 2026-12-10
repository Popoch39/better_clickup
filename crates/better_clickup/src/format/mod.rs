//! Text the user reads, built from data.

mod failure_message;
mod initials;
mod relative_time;
mod status_label;

pub use failure_message::{
    board_failure_message, failure_message, move_failure_message, sign_in_failure_message,
    space_content_failure_message, spaces_failure_message,
};
pub use initials::{initial, initials};
pub use relative_time::relative_time;
pub use status_label::status_label;
