//! The pieces a Task shows on its card: its id and priority, its Subtask bar, its tags, due date
//! and assignees, the mark of its Status, and the ring of the Status of a Subtask. Each piece renders on its own, so that other views
//! of a Task, such as the drawer, reuse it.

mod due_pill;
mod id_row;
mod meta_row;
mod priority_mark;
mod status_dot;
mod status_ring;
mod subtask_row;
mod tag_pill;
mod unassigned_mark;

pub(super) use due_pill::{due_colors, due_pill};
pub(super) use id_row::id_row;
pub(super) use meta_row::meta_row;
pub(super) use priority_mark::{priority_color, priority_label, priority_mark};
pub(super) use status_dot::status_dot;
pub(super) use status_ring::status_ring;
pub(super) use subtask_row::subtask_row;
pub(super) use tag_pill::{tag_names, tag_pill};
pub(super) use unassigned_mark::{small_unassigned_mark, unassigned_mark};
