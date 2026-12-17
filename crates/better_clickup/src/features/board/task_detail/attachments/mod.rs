//! The Attachments of a Task, under its description in the drawer and the sheet: a tile for each
//! file, with the preview of an image or the icon of its type, and its name. A click views an image
//! whole, among the other images of the Task, and opens any other file outside the application.

mod file_type;
mod section;
mod tile;

#[cfg(test)]
pub use section::ATTACHMENTS_SELECTOR;
pub use section::TaskAttachments;
#[cfg(test)]
pub use tile::TILE_SELECTOR;
