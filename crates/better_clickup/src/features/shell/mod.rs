//! The Spatial shell of a Session: the rail, the sidebar with the Spaces tree of the Workspace
//! shown, and the main area with the List open.

mod main_area;
mod navigation;
mod page;
mod rail;
mod sidebar;
mod update_toast;
mod view;

pub use view::ShellView;
