//! Home: the page the app opens on, with the Tasks assigned to the Authorized User in the
//! Workspace shown, sorted by their Due date.

mod buckets;
mod card;
mod greeting;
mod load;
mod no_due_date_card;
mod opening;
mod overdue_card;
mod page;
mod search_button;
mod task_row;

pub use page::HomePage;
