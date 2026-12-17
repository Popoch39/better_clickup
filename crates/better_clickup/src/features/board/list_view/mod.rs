//! The List view of the open List: one row per Task, grouped by Status, in one panel under its
//! header.

mod done_toggle;
mod folds;
mod grid;
mod group_header;
mod header;
mod row_list;
mod rows;
mod skeleton;
mod status_check;
mod task_row;
mod view;

pub use view::ListView;
