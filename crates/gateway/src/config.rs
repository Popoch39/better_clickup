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
/// The environment variable that holds the public HTTPS URL of the Gateway, where ClickUp
/// delivers webhooks. Without it the Gateway cannot push Change notices.
pub const PUBLIC_URL_VAR: &str = "GATEWAY_PUBLIC_URL";
/// The environment variable that holds the client id of the OAuth App users sign in through.
pub const OAUTH_CLIENT_ID_VAR: &str = "GATEWAY_CLICKUP_CLIENT_ID";
/// The environment variable that holds the client secret of the OAuth App.
pub const OAUTH_CLIENT_SECRET_VAR: &str = "GATEWAY_CLICKUP_CLIENT_SECRET";
/// The environment variable that holds the redirect URL registered in the OAuth App: the route
/// of the Gateway ClickUp sends the browser back to, `<Gateway URL>/sign-in/oauth/callback`.
pub const OAUTH_REDIRECT_URL_VAR: &str = "GATEWAY_OAUTH_REDIRECT_URL";
/// The environment variable that sets how long a webhook is kept once no stream of its user and
/// Workspace is open, in seconds.
pub const WEBHOOK_IDLE_DELAY_VAR: &str = "GATEWAY_WEBHOOK_IDLE_DELAY_SECONDS";
/// The environment variable that holds how many requests a Session may make per window.
pub const SESSION_RATE_LIMIT_REQUESTS_VAR: &str = "GATEWAY_SESSION_RATE_LIMIT_REQUESTS";
/// The environment variable that holds the window of the rate limit per Session, in seconds.
pub const SESSION_RATE_LIMIT_WINDOW_SECONDS_VAR: &str = "GATEWAY_SESSION_RATE_LIMIT_WINDOW_SECONDS";

const DEFAULT_CLICKUP_BASE_URL: &str = "https://api.clickup.com/api";
/// The client of the ClickUp crate takes a stream silent for 45 seconds as dropped.
const DEFAULT_KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(15);
const ENCRYPTION_KEY_LENGTH: usize = 32;
const DEFAULT_SESSION_LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const DEFAULT_SESSION_PURGE_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Long enough for the app to exchange the code the moment the browser hands it over, short
/// enough that a code seen later is worthless.
const DEFAULT_ONE_TIME_CODE_LIFETIME: Duration = Duration::from_secs(60);
const DEFAULT_WEBHOOK_IDLE_DELAY: Duration = Duration::from_secs(15 * 60);
/// Twice what ClickUp lets one token make per minute, so that ClickUp's own limit is the one a
/// normal client meets first.
const DEFAULT_SESSION_RATE_LIMIT: RateLimit = RateLimit {
    requests: 200,
    window: Duration::from_secs(60),
};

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
    /// The URL ClickUp reaches the Gateway at, such as `https://gateway.example`. Without one
    /// the Gateway registers no webhook and cannot push Change notices.
    pub public_url: Option<String>,
    /// How long a stream of Change notices stays silent before a keep-alive is sent on it.
    pub keep_alive_interval: Duration,
    /// How long a webhook is kept once no stream of its user and Workspace is open, 15 minutes by
    /// default. It is then deleted at ClickUp.
    pub webhook_idle_delay: Duration,
    /// How many requests to ClickUp each Session may make through the Gateway.
    pub session_rate_limit: RateLimit,
    /// The OAuth App users sign in through. Without one, signing in through OAuth is
    /// unavailable.
    pub oauth: Option<OAuthConfig>,
    /// How long the one-time code that ends an OAuth sign-in can be exchanged for a Session
    /// Token, one minute by default.
    pub one_time_code_lifetime: Duration,
}

impl Config {
    /// Reads the configuration from the environment: [`CLICKUP_BASE_URL_VAR`] (optional, the
    /// public ClickUp API by default), [`STORE_PATH_VAR`], [`ENCRYPTION_KEY_VAR`],
    /// [`SESSION_RATE_LIMIT_REQUESTS_VAR`] and [`SESSION_RATE_LIMIT_WINDOW_SECONDS_VAR`] (both
    /// optional, 200 requests per 60 seconds by default), [`PUBLIC_URL_VAR`] (optional), and
    /// [`SESSION_LIFETIME_VAR`] and [`SESSION_PURGE_INTERVAL_VAR`] (both optional, 30 days and one
    /// hour by default), and [`WEBHOOK_IDLE_DELAY_VAR`] (optional, 15 minutes by default).
    ///
    /// # Errors
    ///
    /// [`ConfigError`] when a required variable is missing, or the key, a number or a duration is
    /// not valid.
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
            public_url: lookup(PUBLIC_URL_VAR).filter(|url| !url.trim().is_empty()),
            keep_alive_interval: DEFAULT_KEEP_ALIVE_INTERVAL,
            webhook_idle_delay: seconds(&lookup, WEBHOOK_IDLE_DELAY_VAR)?
                .unwrap_or(DEFAULT_WEBHOOK_IDLE_DELAY),
            session_rate_limit: RateLimit::from_lookup(&lookup)?,
            oauth: OAuthConfig::from_lookup(&lookup)?,
            one_time_code_lifetime: DEFAULT_ONE_TIME_CODE_LIFETIME,
        })
    }
}

/// The OAuth App users sign in through: the client id and client secret ClickUp gave when it was
/// created, and the redirect URL registered in it.
///
/// Its `Debug` form hides the client secret, so it cannot end up in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct OAuthConfig {
    /// The client id of the OAuth App.
    pub client_id: String,
    /// The client secret of the OAuth App.
    pub client_secret: String,
    /// The redirect URL registered in the OAuth App, where ClickUp sends the browser back to
    /// the Gateway: `<Gateway URL>/sign-in/oauth/callback`.
    pub redirect_url: String,
}

impl OAuthConfig {
    /// Reads the OAuth App from `lookup`: none when neither its client id nor its client secret
    /// is set, and all three variables are required otherwise.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, ConfigError> {
        let variable = |name| lookup(name).filter(|value| !value.trim().is_empty());
        let (client_id, client_secret) = (
            variable(OAUTH_CLIENT_ID_VAR),
            variable(OAUTH_CLIENT_SECRET_VAR),
        );
        if client_id.is_none() && client_secret.is_none() {
            return Ok(None);
        }
        let required = |value: Option<String>, name| value.ok_or(ConfigError::Missing(name));
        Ok(Some(Self {
            client_id: required(client_id, OAUTH_CLIENT_ID_VAR)?,
            client_secret: required(client_secret, OAUTH_CLIENT_SECRET_VAR)?,
            redirect_url: required(variable(OAUTH_REDIRECT_URL_VAR), OAUTH_REDIRECT_URL_VAR)?,
        }))
    }
}

impl fmt::Debug for OAuthConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthConfig")
            .field("client_id", &self.client_id)
            .field("redirect_url", &self.redirect_url)
            .finish_non_exhaustive()
    }
}

/// How many requests a Session may make per window of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    /// The requests allowed in a window.
    pub requests: u32,
    /// The length of a window, which starts at the first request after the previous one ended.
    pub window: Duration,
}

impl RateLimit {
    /// Reads the rate limit per Session from `lookup`, the default for what is not set.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let requests = number(&lookup, SESSION_RATE_LIMIT_REQUESTS_VAR)?
            .unwrap_or(DEFAULT_SESSION_RATE_LIMIT.requests);
        let window = number(&lookup, SESSION_RATE_LIMIT_WINDOW_SECONDS_VAR)?
            .map_or(DEFAULT_SESSION_RATE_LIMIT.window, Duration::from_secs);
        Ok(Self { requests, window })
    }
}

/// The number the variable `name` holds, if it is set.
fn number<T: std::str::FromStr>(
    lookup: impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Result<Option<T>, ConfigError> {
    lookup(name)
        .map(|value| {
            value
                .trim()
                .parse()
                .map_err(|_| ConfigError::NotANumber(name))
        })
        .transpose()
}

/// The duration the variable `name` gives in seconds, if it is set. Zero is refused.
fn seconds(
    lookup: impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Result<Option<Duration>, ConfigError> {
    match number(lookup, name)? {
        Some(0) => Err(ConfigError::ZeroDuration(name)),
        seconds => Ok(seconds.map(Duration::from_secs)),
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
    /// A variable that holds a number holds something else.
    #[error("the environment variable {0} must be a whole number")]
    NotANumber(&'static str),
    /// A duration that must not be zero is zero.
    #[error("the environment variable {0} must be more than zero seconds")]
    ZeroDuration(&'static str),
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
    fn reads_the_public_url_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (PUBLIC_URL_VAR, "https://gateway.example"),
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.public_url),
            Ok(Some("https://gateway.example".to_owned()))
        );
    }

    #[test]
    fn has_no_public_url_by_default() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(config.map(|config| config.public_url), Ok(None));
    }

    #[test]
    fn an_empty_public_url_is_none() {
        let config = Config::from_lookup(environment(&[
            (PUBLIC_URL_VAR, " "),
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(config.map(|config| config.public_url), Ok(None));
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
            Some(ConfigError::NotANumber(SESSION_LIFETIME_VAR))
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
            Some(ConfigError::ZeroDuration(SESSION_PURGE_INTERVAL_VAR))
        );
    }

    #[test]
    fn a_webhook_is_kept_15_minutes_without_a_stream_by_default() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.webhook_idle_delay),
            Ok(Duration::from_secs(15 * 60))
        );
    }

    #[test]
    fn reads_the_webhook_idle_delay_in_seconds_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (WEBHOOK_IDLE_DELAY_VAR, "60"),
        ]));

        assert_eq!(
            config.map(|config| config.webhook_idle_delay),
            Ok(Duration::from_secs(60))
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

    #[test]
    fn reads_the_rate_limit_per_session_from_the_environment() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (SESSION_RATE_LIMIT_REQUESTS_VAR, "30"),
            (SESSION_RATE_LIMIT_WINDOW_SECONDS_VAR, "10"),
        ]));

        assert_eq!(
            config.map(|config| config.session_rate_limit),
            Ok(RateLimit {
                requests: 30,
                window: Duration::from_secs(10)
            })
        );
    }

    #[test]
    fn limits_each_session_to_200_requests_per_minute_by_default() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ]));

        assert_eq!(
            config.map(|config| config.session_rate_limit),
            Ok(RateLimit {
                requests: 200,
                window: Duration::from_secs(60)
            })
        );
    }

    /// The variables of an environment with the store, the key and these OAuth App variables.
    fn with_oauth(oauth: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        let mut variables = vec![
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
        ];
        variables.extend_from_slice(oauth);
        variables
    }

    #[test]
    fn reads_the_oauth_app_from_the_environment() {
        let config = Config::from_lookup(environment(&with_oauth(&[
            (OAUTH_CLIENT_ID_VAR, "CLIENTID"),
            (OAUTH_CLIENT_SECRET_VAR, "CLIENTSECRET"),
            (
                OAUTH_REDIRECT_URL_VAR,
                "https://gateway.example/sign-in/oauth/callback",
            ),
        ])));

        assert_eq!(
            config.map(|config| config.oauth),
            Ok(Some(OAuthConfig {
                client_id: "CLIENTID".to_owned(),
                client_secret: "CLIENTSECRET".to_owned(),
                redirect_url: "https://gateway.example/sign-in/oauth/callback".to_owned(),
            }))
        );
    }

    #[test]
    fn has_no_oauth_app_when_the_environment_names_none() {
        let config = Config::from_lookup(environment(&with_oauth(&[])));

        assert_eq!(config.map(|config| config.oauth), Ok(None));
    }

    #[test]
    fn an_oauth_app_without_its_client_secret_is_an_error() {
        let config = Config::from_lookup(environment(&with_oauth(&[
            (OAUTH_CLIENT_ID_VAR, "CLIENTID"),
            (
                OAUTH_REDIRECT_URL_VAR,
                "https://gateway.example/sign-in/oauth/callback",
            ),
        ])));

        assert_eq!(
            config.err(),
            Some(ConfigError::Missing(OAUTH_CLIENT_SECRET_VAR))
        );
    }

    #[test]
    fn an_oauth_app_without_its_redirect_url_is_an_error() {
        let config = Config::from_lookup(environment(&with_oauth(&[
            (OAUTH_CLIENT_ID_VAR, "CLIENTID"),
            (OAUTH_CLIENT_SECRET_VAR, "CLIENTSECRET"),
        ])));

        assert_eq!(
            config.err(),
            Some(ConfigError::Missing(OAUTH_REDIRECT_URL_VAR))
        );
    }

    #[test]
    fn the_debug_form_of_the_oauth_app_hides_its_client_secret() {
        let oauth = OAuthConfig {
            client_id: "CLIENTID".to_owned(),
            client_secret: "CLIENTSECRET".to_owned(),
            redirect_url: "https://gateway.example/sign-in/oauth/callback".to_owned(),
        };

        assert!(!format!("{oauth:?}").contains("CLIENTSECRET"));
    }

    #[test]
    fn a_rate_limit_that_is_not_a_number_is_an_error() {
        let config = Config::from_lookup(environment(&[
            (STORE_PATH_VAR, "/var/lib/gateway/store.sqlite"),
            (ENCRYPTION_KEY_VAR, KEY),
            (SESSION_RATE_LIMIT_REQUESTS_VAR, "many"),
        ]));

        assert_eq!(
            config.err(),
            Some(ConfigError::NotANumber(SESSION_RATE_LIMIT_REQUESTS_VAR))
        );
    }
}
