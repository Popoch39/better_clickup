//! Remote images: the HTTP client gpui loads them with, and the loader that shrinks an avatar to
//! the pixels it is drawn on.

mod avatar_loader;
mod http_client;

pub use avatar_loader::{AvatarLoader, AvatarSource};
pub use http_client::ImageHttpClient;
