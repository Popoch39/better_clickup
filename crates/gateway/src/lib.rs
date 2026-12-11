//! The Gateway: the server every exchange between the app and ClickUp goes through. It signs
//! users in, keeps their ClickUp credential encrypted, and forwards their requests to ClickUp.
//!
//! The crate is a library, so tests can start a Gateway in process with [`router`], and a binary
//! that serves it with a configuration read from the environment.

#![deny(missing_docs)]

mod cipher;
mod config;
mod error;
mod idle_webhooks;
mod oauth;
mod push;
mod rate_limit;
mod routes;
mod session_lifetime;
mod session_token;
mod short_lived;
mod state;
mod store;
mod webhook_lifecycle;

use std::sync::Arc;

use axum::Router;

pub use config::{Config, ConfigError, EncryptionKey, OAuthConfig, RateLimit, StoreLocation};
pub use error::Error;

use cipher::CredentialCipher;
use oauth::OAuthSignIns;
use push::Push;
use rate_limit::SessionRateLimiter;
use state::AppState;
use store::Store;

/// Builds the router of a Gateway from its configuration, opening its store, and starts purging
/// its expired Sessions and deleting its idle webhooks on the current tokio runtime until the
/// router is dropped.
///
/// # Errors
///
/// [`Error::Store`] when the store cannot be opened, [`Error::Http`] when the HTTP stack that
/// talks to ClickUp cannot be set up.
pub async fn router(config: Config) -> Result<Router, Error> {
    let state = AppState {
        store: Store::open(&config.store).await?,
        cipher: CredentialCipher::new(&config.encryption_key),
        http: reqwest::Client::builder().build()?,
        clickup_base_url: config.clickup_base_url,
        session_lifetime: config.session_lifetime,
        push: Push::new(config.public_url, config.keep_alive_interval),
        rate_limiter: SessionRateLimiter::new(config.session_rate_limit),
        oauth: OAuthSignIns::new(config.oauth, config.one_time_code_lifetime),
    };
    let state = Arc::new(state);
    session_lifetime::spawn_purge(Arc::downgrade(&state), config.session_purge_interval);
    idle_webhooks::spawn_idle_check(Arc::downgrade(&state), config.webhook_idle_delay);
    Ok(routes::router(state))
}
