//! Why a Gateway could not start.

/// Why a Gateway could not be built from its configuration.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The store could not be opened or prepared.
    #[error("could not open the store")]
    Store(#[from] sqlx::Error),
    /// The HTTP stack that talks to ClickUp could not be set up.
    #[error("could not set up the HTTP client")]
    Http(#[from] reqwest::Error),
}
