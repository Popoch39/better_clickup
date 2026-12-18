//! Home: the page the app opens on, with the Tasks assigned to the Authorized User in the
//! Workspace shown, sorted by their Due date.

mod buckets;
mod card;
mod greeting;
mod load;
mod opening;
mod overdue_card;
mod page;
mod refresh;
mod search_button;
mod task_row;
mod updated_label;

pub use page::HomePage;
