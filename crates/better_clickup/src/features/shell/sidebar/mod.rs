//! The sidebar of the shell: the Workspace selector, the Search row and the Spaces › Folders ›
//! Lists tree, which scrolls to a row the Session reveals.

mod reveal;
mod search_row;
mod space_content;
mod space_tree;
mod view;
mod workspace_selector;

pub use reveal::SidebarScroll;
pub use view::Sidebar;
