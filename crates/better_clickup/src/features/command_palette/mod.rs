//! The Command palette: the panel opened from the keyboard, over whatever the window shows, to
//! find something by name and go to it.
//!
//! `search` and `shown_results` hold what it finds and highlights, `session_catalog` gathers
//! what it searches from the Session, and `task_index` holds the Tasks of the Workspace shown,
//! all without gpui; `task_indexer` loads those Tasks; `view` is the panel, drawn by
//! `field_row`, `results_list` and `footer`; `keys` binds its shortcut.

mod field_row;
#[cfg(test)]
mod fixtures;
mod fold;
mod footer;
mod keys;
mod results_list;
mod search;
mod session_catalog;
mod shown_results;
mod task_index;
mod task_indexer;
mod view;

pub use keys::{Toggle, bind_command_palette_keys, shortcut_label};
pub use view::CommandPalette;
