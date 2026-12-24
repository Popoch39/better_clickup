//! The Filter menu of the toolbar: the priorities, the assignees and the tags the Tasks of the
//! open List can be kept by, each group under its title, narrowed down by a search. A click or
//! Enter picks a criterion or takes it off, and the menu stays open for the next one.

mod keys;
mod menu;
mod panel;
mod rows;
mod shown;

pub use keys::bind_filter_menu_keys;
pub use menu::filter_menu;
pub use panel::FilterPanel;
