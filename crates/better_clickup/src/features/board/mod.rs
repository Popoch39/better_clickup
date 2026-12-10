//! The Board view of the open List.

mod card;
mod card_context;
mod column;
mod column_view;
mod columns;
mod dock;
mod drag;
mod drawer;
mod due_date;
mod failure;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod frame_bench;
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
