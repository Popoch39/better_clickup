//! Whether a newer release of the app is out: the version this build is, the latest release
//! published on GitHub, and the check that compares them, which the Preferences page runs.

mod entity;
mod latest_release;
mod version;

pub use entity::{UpdateCheck, UpdateState};
pub use latest_release::Release;
