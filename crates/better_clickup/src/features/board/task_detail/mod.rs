//! What the drawer and the sheet of a Task both show: the Task they keep as they leave, and its
//! Comments.

mod comment_row;
mod comments;
mod shown;

pub use comments::{CommentsSection, comment_list};
pub use shown::{Shown, remember_shown};
