//! Text the user reads, built from data.

mod failure_message;
mod initials;

pub use failure_message::{
    failure_message, sign_in_failure_message, space_content_failure_message, spaces_failure_message,
};
pub use initials::{initial, initials};
