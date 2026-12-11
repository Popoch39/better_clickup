//! The client: one operation per ClickUp endpoint, grouped by area in the child modules, and
//! the HTTP plumbing every operation shares.

mod board;
mod change_notices;
mod comments;
mod hierarchy;
mod members;
mod sign_out;
mod task;
mod user;
mod webhook;
mod workspace_tasks;

pub use change_notices::ChangeNotices;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use reqwest::{Method, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::wire;

pub(crate) const DEFAULT_BASE_URL: &str = "https://api.clickup.com/api";
/// The `ECODE` of the HTTP 400 ClickUp answers when the `Authorization` header is missing or empty.
const MISSING_AUTHORIZATION_ECODE: &str = "OAUTH_017";
const RATE_LIMIT_RESET_HEADER: &str = "x-ratelimit-reset";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How many Tasks ClickUp puts in a full page.
const TASKS_PER_PAGE: usize = 100;

/// A ClickUp API v2 client acting with one credential: an Access Token or a Personal API Token.
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    authorization: HeaderValue,
}

impl Client {
    /// Builds a client that acts with an Access Token, sent as a `Bearer` `Authorization` value.
    ///
    /// `base_url` replaces the public ClickUp API root, for a simulated server.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when the Access Token cannot be sent as a header value, since
    /// ClickUp could never accept it. [`Error::Transport`] when the HTTP stack cannot be set up.
    pub fn with_access_token(access_token: &str, base_url: Option<&str>) -> Result<Self, Error> {
        Self::new(&format!("Bearer {access_token}"), base_url)
    }

    /// Builds a client that acts with a Personal API Token, sent as the raw `Authorization`
    /// value.
    ///
    /// `base_url` replaces the public ClickUp API root, for a simulated server.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when the token cannot be sent as a header value, since ClickUp
    /// could never accept it. [`Error::Transport`] when the HTTP stack cannot be set up.
    pub fn with_personal_api_token(token: &str, base_url: Option<&str>) -> Result<Self, Error> {
        Self::new(token, base_url)
    }

    /// Builds a client that sends `authorization` as the `Authorization` value as it is: a
    /// credential already in the form ClickUp takes it, raw for a Personal API Token, `Bearer`
    /// for an Access Token.
    ///
    /// `base_url` replaces the public ClickUp API root, for a simulated server.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when `authorization` cannot be sent as a header value, since
    /// ClickUp could never accept it. [`Error::Transport`] when the HTTP stack cannot be set up.
    pub fn with_authorization(authorization: &str, base_url: Option<&str>) -> Result<Self, Error> {
        Self::new(authorization, base_url)
    }

    /// Builds a client that goes through the Gateway at `gateway_url` with a Session Token, sent
    /// as a `Bearer` `Authorization` value. The Gateway acts with the ClickUp credential of the
    /// Session.
    ///
    /// # Errors
    ///
    /// [`Error::Unauthorized`] when the Session Token cannot be sent as a header value, since the
    /// Gateway could never accept it. [`Error::Transport`] when the HTTP stack cannot be set up.
    pub fn with_session_token(session_token: &str, gateway_url: &str) -> Result<Self, Error> {
        Self::new(&format!("Bearer {session_token}"), Some(gateway_url))
    }

    fn new(authorization: &str, base_url: Option<&str>) -> Result<Self, Error> {
        let mut authorization =
            HeaderValue::from_str(authorization).map_err(|_| Error::Unauthorized)?;
        // Keeps the credential out of the debug output of requests and headers.
        authorization.set_sensitive(true);
        Ok(Self {
            http: http_client()?,
            base_url: base_url.unwrap_or(DEFAULT_BASE_URL).to_owned(),
            authorization,
        })
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.base_url);
        let response = self
            .http
            .get(url)
            .header(AUTHORIZATION, self.authorization.clone())
            .send()
            .await
            .map_err(Error::Transport)?;
        read(response).await
    }

    /// Sends `body` as JSON to `path` with `PUT`, and reads the answer into `T`.
    async fn put<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, Error> {
        self.send_json(Method::PUT, path, body).await
    }

    /// Sends `body` as JSON to `path` with `POST`, and reads the answer into `T`.
    async fn post<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, Error> {
        self.send_json(Method::POST, path, body).await
    }

    /// Sends `DELETE` to `path`, and checks that the answer is a success, whatever its body.
    async fn delete(&self, path: &str) -> Result<(), Error> {
        let url = format!("{}{path}", self.base_url);
        let response = self
            .http
            .delete(url)
            .header(AUTHORIZATION, self.authorization.clone())
            .send()
            .await
            .map_err(Error::Transport)?;
        read_success(response).await
    }

    /// Sends `body` as JSON to `path` with `method`, and reads the answer into `T`.
    async fn send_json<B: Serialize, T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: &B,
    ) -> Result<T, Error> {
        read(self.request_json(method, path, body).await?).await
    }

    /// Sends `body` as JSON to `path` with `method`, and checks that the answer is a success,
    /// whatever its body.
    async fn send_json_for_success<B: Serialize>(
        &self,
        method: Method,
        path: &str,
        body: &B,
    ) -> Result<(), Error> {
        read_success(self.request_json(method, path, body).await?).await
    }

    /// Sends `body` as JSON to `path` with `method`, and returns the answer, whatever it is.
    async fn request_json<B: Serialize>(
        &self,
        method: Method,
        path: &str,
        body: &B,
    ) -> Result<Response, Error> {
        let url = format!("{}{path}", self.base_url);
        let body = serde_json::to_vec(body).expect("a request body always serializes");
        self.http
            .request(method, url)
            .header(AUTHORIZATION, self.authorization.clone())
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await
            .map_err(Error::Transport)
    }
}

/// The HTTP client every request to ClickUp goes through.
pub(crate) fn http_client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(Error::Transport)
}

/// Reads the body of a success into `T`, or turns a failure into the matching typed error.
pub(crate) async fn read<T: DeserializeOwned>(response: Response) -> Result<T, Error> {
    let status = response.status();
    let reset_at = rate_limit_reset(response.headers());
    let body = response.bytes().await.map_err(Error::Transport)?;
    if status.is_success() {
        return serde_json::from_slice(&body).map_err(Error::Decode);
    }
    Err(failure(status, reset_at, &body))
}

/// Checks that a response is a success, whatever its body, or turns a failure into the matching
/// typed error.
async fn read_success(response: Response) -> Result<(), Error> {
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let reset_at = rate_limit_reset(response.headers());
    let body = response.bytes().await.map_err(Error::Transport)?;
    Err(failure(status, reset_at, &body))
}

/// Turns a non-success response into the matching typed error.
fn failure(status: StatusCode, reset_at: Option<SystemTime>, body: &[u8]) -> Error {
    let wire::ErrorBody { err, ecode } = serde_json::from_slice(body).unwrap_or_default();
    match status {
        StatusCode::UNAUTHORIZED => Error::Unauthorized,
        StatusCode::BAD_REQUEST if ecode.as_deref() == Some(MISSING_AUTHORIZATION_ECODE) => {
            Error::Unauthorized
        }
        StatusCode::TOO_MANY_REQUESTS => Error::RateLimited { reset_at },
        _ => Error::Api {
            status: status.as_u16(),
            message: err,
            code: ecode,
        },
    }
}

/// Reads `X-RateLimit-Reset`, a Unix timestamp in seconds.
fn rate_limit_reset(headers: &HeaderMap) -> Option<SystemTime> {
    let seconds = headers
        .get(RATE_LIMIT_RESET_HEADER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}
