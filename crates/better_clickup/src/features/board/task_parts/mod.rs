//! The pieces a Task shows on its card: its id and priority, its Subtask bar, its tags, due date
//! and assignees, and the ring of the Status of a Subtask. Each piece renders on its own, so that other views
//! of a Task, such as the drawer, reuse it.

mod assignee_marks;
mod due_pill;
mod id_row;
mod priority_mark;
mod status_ring;
mod subtask_row;
mod tag_pill;
mod unassigned_mark;

pub(super) use assignee_marks::assignee_marks;
pub(super) use due_pill::due_pill;
pub(super) use id_row::id_row;
pub(super) use priority_mark::priority_color;
pub(crate) use priority_mark::priority_label;
pub(crate) use priority_mark::priority_mark;
pub(super) use status_ring::status_ring;
pub(super) use subtask_row::subtask_row;
pub(super) use tag_pill::{TagLabel, tag_labels, tag_pill};
pub(super) use unassigned_mark::{small_unassigned_mark, unassigned_mark};
