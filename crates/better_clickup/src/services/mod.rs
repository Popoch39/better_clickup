//! The runtime and IO bridges the interface relies on. Nothing here draws.

mod atomic_file;
mod attachment_cache;
mod cache;
mod config_folder;
mod credential_store;
mod images;
mod oauth_callback;
mod runtime_bridge;
#[cfg(test)]
mod test_folder;

pub use atomic_file::write_atomically;
pub use attachment_cache::AttachmentCache;
pub use cache::{clear_caches, install_caches};
pub use config_folder::config_folder;
#[cfg(test)]
pub use credential_store::MemoryStore;
pub use credential_store::{
    CredentialStore, SystemKeyring, forget_credential, keep_credential, load_credential,
    remove_credential,
};
pub use images::{
    AvatarLoader, AvatarSource, CoverLoader, CoverSource, Fit, ImageHttpClient, is_portrait,
};
pub use oauth_callback::{CALLBACK_PORT, CallbackListener, random_state};
pub use runtime_bridge::RuntimeBridge;
#[cfg(test)]
pub use test_folder::TestFolder;
