//! The configuration of a Gateway, and how it is read from the environment.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// The environment variable that replaces the public ClickUp API root.
pub const CLICKUP_BASE_URL_VAR: &str = "GATEWAY_CLICKUP_BASE_URL";
/// The environment variable that names the file of the store.
pub const STORE_PATH_VAR: &str = "GATEWAY_STORE_PATH";
/// The environment variable that holds the encryption key, as 64 hexadecimal digits.
pub const ENCRYPTION_KEY_VAR: &str = "GATEWAY_ENCRYPTION_KEY";
/// The environment variable that sets how long a Session lasts after its last use, in seconds.
pub const SESSION_LIFETIME_VAR: &str = "GATEWAY_SESSION_LIFETIME_SECONDS";
/// The environment variable that sets how often expired Sessions are purged, in seconds.
pub const SESSION_PURGE_INTERVAL_VAR: &str = "GATEWAY_SESSION_PURGE_INTERVAL_SECONDS";

const DEFAULT_CLICKUP_BASE_URL: &str = "https://api.clickup.com/api";
const ENCRYPTION_KEY_LENGTH: usize = 32;
const DEFAULT_SESSION_LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const DEFAULT_SESSION_PURGE_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Everything a Gateway needs to start.
#[derive(Debug)]
pub struct Config {
    /// The root of the ClickUp API the Gateway forwards to, such as
    /// `https://api.clickup.com/api`.
    pub clickup_base_url: String,
    /// Where the Sessions and the ClickUp credentials are kept.
    pub store: StoreLocation,
    /// The key the ClickUp credentials are encrypted with in the store.
    pub encryption_key: EncryptionKey,
    /// How long a Session lasts after its last use, 30 days by default.
    pub session_lifetime: Duration,
    /// How often expired Sessions are deleted with their ClickUp credential, every hour by
    /// default.
    pub session_purge_interval: Duration,
}

impl Config {
    /// Reads the configuration from the environment: [`CLICKUP_BASE_URL_VAR`] (optional, the
    /// public ClickUp API by default), [`STORE_PATH_VAR`], [`ENCRYPTION_KEY_VAR`], and the
    /// optional [`SESSION_LIFETIME_VAR`] and [`SESSION_PURGE_INTERVAL_VAR`].
    ///
    /// # Errors
    ///
    /// [`ConfigError`] when a required variable is missing, or the key or a duration is not
    /// valid.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads the configuration from `lookup`, which gives the value of a variable by name.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let required = |name| lookup(name).ok_or(ConfigError::Missing(name));
        Ok(Self {
            clickup_base_url: lookup(CLICKUP_BASE_URL_VAR)
                .unwrap_or_else(|| DEFAULT_CLICKUP_BASE_URL.to_owned()),
            store: StoreLocation::File(required(STORE_PATH_VAR)?.into()),
            encryption_key: EncryptionKey::from_hex(&required(ENCRYPTION_KEY_VAR)?)?,
            session_lifetime: seconds(&lookup, SESSION_LIFETIME_VAR)?
                .unwrap_or(DEFAULT_SESSION_LIFETIME),
            session_purge_interval: seconds(&lookup, SESSION_PURGE_INTERVAL_VAR)?
                .unwrap_or(DEFAULT_SESSION_PURGE_INTERVAL),
        })
    }
}

/// The duration the variable `name` gives as a positive whole number of seconds, if it is set.
fn seconds(
    lookup: impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Result<Option<Duration>, ConfigError> {
    let Some(value) = lookup(name) else {
        return Ok(None);
    };
    match value.trim().parse() {
        Ok(seconds) if seconds > 0 => Ok(Some(Duration::from_secs(seconds))),
        _ => Err(ConfigError::InvalidDuration(name)),
    }
}

/// Where a Gateway keeps its store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreLocation {
    /// A SQLite file at this path, created when missing.
    File(PathBuf),
    /// Memory only, lost when the Gateway stops: for tests.
    InMemory,
}

/// The 256-bit key the ClickUp credentials are encrypted with.
///
/// Its `Debug` form hides the key, so it cannot end up in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct EncryptionKey(pub(crate) [u8; ENCRYPTION_KEY_LENGTH]);

impl EncryptionKey {
    /// Reads a key written as 64 hexadecimal digits.
    ///
    /// # Errors
    ///
    /// [`ConfigError::InvalidEncryptionKey`] when `hex` is not 32 bytes in hexadecimal.
    pub fn from_hex(hex: &str) -> Result<Self, ConfigError> {
        let mut key = [0; ENCRYPTION_KEY_LENGTH];
        hex::decode_to_slice(hex.trim(), &mut key)
            .map_err(|_| ConfigError::InvalidEncryptionKey)?;
        Ok(Self(key))
    }
}

impl fmt::Debug for EncryptionKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EncryptionKey(..)")
    }
}

/// Why the configuration could not be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    /// A required environment variable is not set.
    #[error("the environment variable {0} is not set")]
    Missing(&'static str),
    /// The encryption key is not 32 bytes written in hexadecimal.
    #[error("the encryption key must be 64 hexadecimal digits")]
    InvalidEncryptionKey,
    /// A duration is not a positive whole number of seconds.
    #[error("the environment variable {0} must be a positive whole number of seconds")]
    InvalidDuration(&'static str),
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    /// An environment holding these variables only.
    fn environment(variables: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let variables: Vec<(String, String)> = variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        move |name| {
            variables
                .iter()
                .find(|(variable, _)| variable == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn reads_the_clickup_base_url_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (CLICKUP_BASE_URL_VAR, "http://127.0.0.1:9000"),
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.clickup_base_url),
            Ok("http://127.0.0.1:9000".to_owned())
        );
    }

    #[test]
    fn forwards_to_the_public_clickup_api_by_default() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.clickup_base_url),
            Ok("https://api.clickup.com/api".to_owned())
        );
    }

    #[test]
    fn reads_the_store_path_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.store),
            Ok(StoreLocation::File("/var/lib/gateway/store.sqlite".into()))
        );
    }

    #[test]
    fn reads_the_encryption_key_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        let expected: [u8; 32] = std::array::from_fn(|index| index as u8);
        assert_eq!(
            config.map(|config| config.encryption_key),
            Ok(EncryptionKey(expected))
        );
    }

    #[test]
    fn a_missing_store_path_is_an_error() {
        let config = Config::from_lookup(environment(&[(ENCRYPTION_KEY_VAR, KEY)]));

        assert_eq!(config.err(), Some(ConfigError::Missing(STORE_PATH_VAR)));
    }

    #[test]
    fn a_missing_encryption_key_is_an_error() {
        let config = Config::from_lookup(environment(&[(
            STORE_PATH_VAR,
            "/var/lib/gateway/store.sqlite",
        )]));

        assert_eq!(config.err(), Some(ConfigError::Missing(ENCRYPTION_KEY_VAR)));
    }

    #[test]
    fn a_session_lasts_30_days_by_default() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.session_lifetime),
            Ok(Duration::from_secs(30 * 24 * 60 * 60))
        );
    }

    #[test]
    fn reads_the_session_lifetime_in_seconds_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (SESSION_LIFETIME_VAR, "3600"),
        ]));

        assert_eq!(
            config.map(|config| config.session_lifetime),
            Ok(Duration::from_secs(3600))
        );
    }

    #[test]
    fn a_session_lifetime_that_is_not_a_number_of_seconds_is_an_error() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (SESSION_LIFETIME_VAR, "30d"),
        ]));

        assert_eq!(
            config.err(),
            Some(ConfigError::InvalidDuration(SESSION_LIFETIME_VAR))
        );
    }

    #[test]
    fn expired_sessions_are_purged_every_hour_by_default() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.session_purge_interval),
            Ok(Duration::from_secs(60 * 60))
        );
    }

    #[test]
    fn reads_the_session_purge_interval_in_seconds_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (SESSION_PURGE_INTERVAL_VAR, "60"),
        ]));

        assert_eq!(
            config.map(|config| config.session_purge_interval),
            Ok(Duration::from_secs(60))
        );
    }

    #[test]
    fn a_session_purge_interval_of_zero_is_an_error() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (SESSION_PURGE_INTERVAL_VAR, "0"),
        ]));

        assert_eq!(
            config.err(),
            Some(ConfigError::InvalidDuration(SESSION_PURGE_INTERVAL_VAR))
        );
    }

    #[test]
    fn an_encryption_key_shorter_than_32_bytes_is_an_error() {
        let key = EncryptionKey::from_hex("000102030405060708090a0b0c0d0e0f");

        assert_eq!(key.err(), Some(ConfigError::InvalidEncryptionKey));
    }

    #[test]
    fn an_encryption_key_that_is_not_hexadecimal_is_an_error() {
        let key = EncryptionKey::from_hex(&"zz".repeat(32));

        assert_eq!(key.err(), Some(ConfigError::InvalidEncryptionKey));
    }

    #[test]
    fn the_debug_form_of_an_encryption_key_hides_it() {
        let key = EncryptionKey::from_hex(KEY).map(|key| format!("{key:?}"));

        assert_eq!(key, Ok("EncryptionKey(..)".to_owned()));
    }
}
