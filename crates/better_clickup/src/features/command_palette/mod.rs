//! The Command palette: the panel opened from the keyboard, over whatever the window shows, to
//! find something by name and go to it.
//!
//! `search` and `shown_results` hold what it finds and highlights, without gpui; `view` is the
//! panel, drawn by `field_row`, `results_list` and `footer`; `keys` binds its shortcut.

mod field_row;
mod fold;
mod footer;
mod keys;
mod results_list;
mod search;
mod shown_results;
mod view;

pub use keys::{Toggle, bind_command_palette_keys, shortcut_label};
pub use view::CommandPalette;
