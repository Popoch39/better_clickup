//! The updates of the app: the version this build is, the latest release published on GitHub,
//! the check that compares them, and the install of a newer release over this build.

mod download;
mod entity;
mod install;
mod latest_release;
mod package;
mod version;

pub use entity::{UpdateCheck, UpdateState};
pub use latest_release::Release;
