//! The Board view of the open List.

mod card;
mod column;
mod columns;
mod dock;
mod drag;
mod due_date;
mod failure;
mod list_header;
mod list_summary;
mod move_failure;
mod skeleton;
mod state;
mod task_move;
mod task_parts;
mod updated_label;
mod view;

pub use view::{BoardView, bind_board_keys};
