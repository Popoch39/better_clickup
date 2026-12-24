//! Text the user reads, built from data.

mod assignee_names;
mod clock_label;
mod duration_label;
mod failure_message;
mod indexing_label;
mod initials;
mod number_label;
mod relative_time;
mod replies_label;
mod results_label;
mod status_label;

pub use assignee_names::assignee_names;
pub use clock_label::clock_label;
pub use duration_label::{duration_label, parse_duration};
pub use failure_message::{
    archive_failure_message, attach_failure_message, board_failure_message,
    bulk_change_failure_message, change_failure_message, comment_delete_failure_message,
    comment_edit_failure_message, comment_post_failure_message, comments_failure_message,
    create_failure_message, delete_failure_message, failure_message, move_failure_message,
    replies_failure_message, reply_post_failure_message, sign_in_failure_message,
    space_content_failure_message, spaces_failure_message,
};
pub use indexing_label::indexing_label;
pub use initials::{initial, initials};
pub use number_label::{number_label, parse_points};
pub use relative_time::relative_time;
pub use replies_label::replies_label;
pub use results_label::results_label;
pub use status_label::status_label;
