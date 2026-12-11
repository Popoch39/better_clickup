//! What every test file needs: a Gateway started in process with its own store, pointed at a
//! simulated ClickUp, and driven through the public client of the ClickUp crate.

use std::path::PathBuf;
use std::time::Duration;

use clickup::{AuthorizedUser, Client};
use gateway::{Config, EncryptionKey, RateLimit, StoreLocation};
use serde_json::json;
use tokio::net::TcpListener;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockBuilder, MockServer, ResponseTemplate};

pub const PERSONAL_API_TOKEN: &str = "pk_81234_TESTPERSONALTOKEN";
pub const ENCRYPTION_KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
pub const OTHER_ENCRYPTION_KEY: &str =
    "f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff000102030405060708090a0b0c0d0e0f";

/// The default lifetime of a Session: 30 days from its last use.
pub const DEFAULT_SESSION_LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// An interval between purges of expired Sessions that no test waits out.
pub const RARE_SESSION_PURGE: Duration = Duration::from_secs(60 * 60);
/// The default delay without a stream after which a webhook is deleted: 15 minutes.
pub const DEFAULT_WEBHOOK_IDLE_DELAY: Duration = Duration::from_secs(15 * 60);

/// A Gateway configuration pointed at `clickup`, with this store and encryption key, a rate
/// limit per Session no test reaches unless it sets its own, and no OAuth App.
pub fn config(clickup: &MockServer, store: StoreLocation, encryption_key: &str) -> Config {
    Config {
        clickup_base_url: clickup.uri(),
        store,
        encryption_key: EncryptionKey::from_hex(encryption_key).expect("the test key is valid"),
        session_lifetime: DEFAULT_SESSION_LIFETIME,
        session_purge_interval: RARE_SESSION_PURGE,
        public_url: None,
        keep_alive_interval: Duration::from_secs(15),
        webhook_idle_delay: DEFAULT_WEBHOOK_IDLE_DELAY,
        session_rate_limit: RateLimit {
            requests: 1_000,
            window: Duration::from_secs(60),
        },
        oauth: None,
        one_time_code_lifetime: Duration::from_secs(60),
    }
}

/// Starts a Gateway on a free local port and returns its URL.
pub async fn start_gateway(config: Config) -> String {
    let router = gateway::router(config).await.expect("the Gateway starts");
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a local port is free");
    let address = listener.local_addr().expect("the listener has an address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://{address}")
}

/// Starts a Gateway with an in-memory store, pointed at `clickup`.
pub async fn start_gateway_for(clickup: &MockServer) -> String {
    start_gateway(config(clickup, StoreLocation::InMemory, ENCRYPTION_KEY)).await
}

/// Starts a Gateway with an in-memory store, pointed at `clickup`, whose Sessions end once
/// unused for `session_lifetime`.
pub async fn start_gateway_with_session_lifetime(
    clickup: &MockServer,
    session_lifetime: Duration,
) -> String {
    start_gateway(Config {
        session_lifetime,
        ..config(clickup, StoreLocation::InMemory, ENCRYPTION_KEY)
    })
    .await
}

/// John Doe, the user [`PERSONAL_API_TOKEN`] acts for.
pub fn john_doe() -> AuthorizedUser {
    AuthorizedUser {
        id: "123".to_owned(),
        username: "John Doe".to_owned(),
        initials: None,
        color: None,
        avatar_url: None,
    }
}

/// ClickUp answers John Doe to a request carrying [`PERSONAL_API_TOKEN`] as the raw
/// `Authorization` value.
pub async fn accept_personal_api_token(clickup: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/v2/user"))
        .and(header("Authorization", PERSONAL_API_TOKEN))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"user": {"id": 123, "username": "John Doe"}})),
        )
        .mount(clickup)
        .await;
}

/// A request ClickUp receives with `http_method` on `request_path`, carrying
/// [`PERSONAL_API_TOKEN`] as the raw `Authorization` value.
pub fn clickup_request(http_method: &str, request_path: &str) -> MockBuilder {
    Mock::given(method(http_method))
        .and(path(request_path))
        .and(header("Authorization", PERSONAL_API_TOKEN))
}

/// A success of ClickUp with this JSON body.
pub fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// Signs in to `gateway` with [`PERSONAL_API_TOKEN`] and returns the Session Token.
pub async fn sign_in(gateway: &str) -> String {
    clickup::sign_in_with_personal_api_token(gateway, PERSONAL_API_TOKEN)
        .await
        .expect("the Gateway accepts the Personal API Token")
}

/// A Gateway with an in-memory store pointed at `clickup`, and the Session Token of John Doe
/// signed in to it with [`PERSONAL_API_TOKEN`].
pub async fn signed_in_gateway(clickup: &MockServer) -> (String, String) {
    accept_personal_api_token(clickup).await;
    let gateway = start_gateway_for(clickup).await;
    let session_token = sign_in(&gateway).await;
    (gateway, session_token)
}

/// Sends `gateway` a request with `http_method` on `request_path`, with `session_token` as a
/// `Bearer` `Authorization` value, as the client of the ClickUp crate does.
pub async fn gateway_request(
    gateway: &str,
    http_method: reqwest::Method,
    request_path: &str,
    session_token: &str,
) -> reqwest::Response {
    reqwest::Client::new()
        .request(http_method, format!("{gateway}{request_path}"))
        .bearer_auth(session_token)
        .send()
        .await
        .expect("the Gateway answers")
}

/// A client of `gateway` that acts with `session_token`.
pub fn client_for(gateway: &str, session_token: &str) -> Client {
    Client::with_session_token(session_token, gateway).expect("the client builds")
}

/// A directory of its own for a store kept in a file, removed when dropped.
pub struct StoreDirectory {
    pub path: PathBuf,
}

impl StoreDirectory {
    pub fn new() -> Self {
        let name = format!("gateway-test-{}", hex::encode(rand::random::<[u8; 8]>()));
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).expect("the temporary directory is writable");
        Self { path }
    }

    /// The store kept in a file of this directory.
    pub fn store(&self) -> StoreLocation {
        StoreLocation::File(self.path.join("gateway.sqlite"))
    }

    /// The bytes of every file of this directory, one after the other.
    pub fn all_bytes(&self) -> Vec<u8> {
        std::fs::read_dir(&self.path)
            .expect("the directory is readable")
            .flat_map(|entry| std::fs::read(entry.expect("the entry is readable").path()))
            .flatten()
            .collect()
    }
}

impl Drop for StoreDirectory {
    fn drop(&mut self) {
        // A leftover directory in the system's temporary directory is harmless.
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
