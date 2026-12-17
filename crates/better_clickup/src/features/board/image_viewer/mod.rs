//! The images of a Task viewed whole, over the whole window, one at a time: those attached to it
//! and those laid in its Comments. The arrows, the keyboard or a strip of thumbnails go from one
//! to the next.

mod controls;
mod filmstrip;
mod gallery;
mod stage;
mod view;

pub use view::{ImageViewer, bind_image_viewer_keys};
