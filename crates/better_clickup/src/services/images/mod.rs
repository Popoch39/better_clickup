//! Remote images: the HTTP client gpui loads them with, the loaders that fit an avatar or a
//! cover to the pixels it is drawn on, and the covers kept on disk.

mod avatar_loader;
mod cover_loader;
mod cover_store;
mod http_client;
mod resample;

pub use avatar_loader::{AvatarLoader, AvatarSource};
pub use cover_loader::{CoverLoader, CoverSource, Fit, is_portrait};
pub use cover_store::CoverStore;
pub use http_client::ImageHttpClient;
