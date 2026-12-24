//! The Attachments of a Task, under its description in the drawer and the sheet: a tile for each
//! file, with the preview of an image or the icon of its type, and its name. A click views an image
//! whole, among the other images of the Task, and opens any other file outside the application.
//! Files are attached from the button of the section or of the composer, by dropping them on the
//! drawer or the sheet, or by pasting them.

mod drop_zone;
mod file_type;
mod pasting;
mod pending_tile;
mod section;
mod tile;

pub use drop_zone::AttachmentDropZone;
#[cfg(test)]
pub use drop_zone::DROP_VEIL_SELECTOR;
pub use pasting::{paste_attachments, paste_binding};
#[cfg(test)]
pub use pending_tile::PENDING_TILE_SELECTOR;
#[cfg(test)]
pub use section::ATTACHMENTS_SELECTOR;
pub use section::TaskAttachments;
#[cfg(test)]
pub use tile::TILE_SELECTOR;
