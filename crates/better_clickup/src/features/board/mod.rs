//! The Board view of the open List.

mod card;
mod column;
mod columns;
mod dock;
mod drag;
mod failure;
mod list_header;
mod move_failure;
mod skeleton;
mod state;
mod task_move;
mod updated_label;
mod view;

pub use view::{BoardView, bind_board_keys};
