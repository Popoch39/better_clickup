//! What signing in through ClickUp OAuth needs, shared by its routes: the OAuth App, the
//! authorizations under way and the one-time codes not exchanged yet.

use std::time::Duration;

use clickup::OAuthApp;

use crate::config::OAuthConfig;
use crate::short_lived::ShortLived;

/// How long a user has to authorize the OAuth App in the browser once the sign-in started.
const AUTHORIZATION_LIFETIME: Duration = Duration::from_secs(10 * 60);
const SECRET_BYTES: usize = 32;

/// The OAuth sign-ins of the Gateway.
pub(crate) struct OAuthSignIns {
    /// The OAuth App users sign in through, if the Gateway has one.
    pub(crate) client: Option<OAuthClient>,
    /// The state the app gave for each authorization under way, by the state the Gateway sent
    /// ClickUp for it.
    pub(crate) authorizations: ShortLived<String>,
    /// Each sign-in ClickUp granted, by the one-time code the app exchanges for a Session Token.
    pub(crate) one_time_codes: ShortLived<Granted>,
}

/// An OAuth sign-in ClickUp granted, waiting for the app to exchange its one-time code.
pub(crate) struct Granted {
    /// The ClickUp id of the Authorized User of the Access Token.
    pub(crate) user_id: String,
    /// The Access Token, sealed, in the form ClickUp takes it as an `Authorization` value.
    pub(crate) sealed_credential: Vec<u8>,
}

/// The OAuth App, and the redirect URL registered in it.
pub(crate) struct OAuthClient {
    pub(crate) app: OAuthApp,
    pub(crate) redirect_url: String,
}

impl OAuthSignIns {
    pub(crate) fn new(config: Option<OAuthConfig>, one_time_code_lifetime: Duration) -> Self {
        Self {
            client: config.map(|config| OAuthClient {
                app: OAuthApp::new(config.client_id, config.client_secret),
                redirect_url: config.redirect_url,
            }),
            authorizations: ShortLived::new(AUTHORIZATION_LIFETIME),
            one_time_codes: ShortLived::new(one_time_code_lifetime),
        }
    }
}

/// A new unguessable secret, such as a state or a one-time code: 256 random bits, written in
/// hexadecimal.
pub(crate) fn random_secret() -> String {
    hex::encode(rand::random::<[u8; SECRET_BYTES]>())
}
