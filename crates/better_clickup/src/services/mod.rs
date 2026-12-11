//! The runtime and IO bridges the interface relies on. Nothing here draws.

mod atomic_file;
mod attachment_cache;
mod cache;
mod change_notices;
mod images;
mod oauth_callback;
mod runtime_bridge;
mod session_token_store;
#[cfg(test)]
mod test_folder;

pub use atomic_file::write_atomically;
pub use attachment_cache::AttachmentCache;
pub use cache::{clear_caches, install_caches};
pub use change_notices::{ChangeNoticeEvent, ChangeNoticeStream};
pub use images::{
    AvatarLoader, AvatarSource, CoverLoader, CoverSource, ImageHttpClient, is_portrait,
};
pub use oauth_callback::{CALLBACK_PORT, CallbackListener, random_state};
pub use runtime_bridge::RuntimeBridge;
#[cfg(test)]
pub use session_token_store::MemoryStore;
pub use session_token_store::{
    SessionTokenStore, SystemKeyring, forget_session_token, keep_session_token, load_session_token,
    remove_session_token,
};
#[cfg(test)]
pub use test_folder::TestFolder;
