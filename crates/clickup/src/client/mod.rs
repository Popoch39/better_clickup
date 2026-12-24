//! The client: one operation per ClickUp endpoint, grouped by area in the child modules, and
//! the HTTP plumbing every operation shares.

mod assigned_tasks;
mod attachments;
mod board;
mod comments;
mod hierarchy;
mod members;
mod rate_limit;
mod status_history;
mod tags;
mod task;
mod user;
mod views;
mod workspace_tasks;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::wire;
use rate_limit::{Priority, RateLimiter};

pub(crate) const DEFAULT_BASE_URL: &str = "https://api.clickup.com/api";
/// The `ECODE` of the HTTP 400 ClickUp answers when the `Authorization` header is missing or empty.
const MISSING_AUTHORIZATION_ECODE: &str = "OAUTH_017";
const RATE_LIMIT_RESET_HEADER: &str = "x-ratelimit-reset";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How many Tasks ClickUp puts in a full page.
const TASKS_PER_PAGE: usize = 100;

/// A ClickUp API v2 client acting with one credential: an Access Token or a Personal API Token.
///
/// Its requests keep the pace of the rate limit of the credential (see the `rate_limit`
/// module), shared with the clients [`Client::background`] makes from it.
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    authorization: HeaderValue,
    limiter: Arc<RateLimiter>,
    priority: Priority,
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

    fn new(authorization: &str, base_url: Option<&str>) -> Result<Self, Error> {
        let mut authorization =
            HeaderValue::from_str(authorization).map_err(|_| Error::Unauthorized)?;
        // Keeps the credential out of the debug output of requests and headers.
        authorization.set_sensitive(true);
        Ok(Self {
            http: http_client()?,
            base_url: base_url.unwrap_or(DEFAULT_BASE_URL).to_owned(),
            authorization,
            limiter: Arc::default(),
            priority: Priority::Foreground,
        })
    }

    /// The same client for work done in the background: its requests share the rate limit of
    /// this one, and leave room to it.
    #[must_use]
    pub fn background(&self) -> Self {
        self.with_priority(Priority::Background)
    }

    /// The same client for what the user sees without waiting on it, such as the Covers of the
    /// cards: its requests share the rate limit of this one, and leave a little room to it.
    #[must_use]
    pub fn secondary(&self) -> Self {
        self.with_priority(Priority::Secondary)
    }

    fn with_priority(&self, priority: Priority) -> Self {
        Self {
            http: self.http.clone(),
            base_url: self.base_url.clone(),
            authorization: self.authorization.clone(),
            limiter: Arc::clone(&self.limiter),
            priority,
        }
    }

    /// Sends `request` once the rate limit leaves it room, with the credential. A rate-limited
    /// answer holds the next requests until the limit resets.
    async fn send(&self, request: RequestBuilder) -> Result<Response, Error> {
        self.limiter.acquire(self.priority).await;
        let response = request
            .header(AUTHORIZATION, self.authorization.clone())
            .send()
            .await
            .map_err(Error::Transport)?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            self.limiter
                .rate_limited(rate_limit_reset(response.headers()));
        }
        Ok(response)
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.base_url);
        let response = self.send(self.http.get(url)).await?;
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
        let response = self.send(self.http.delete(url)).await?;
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

    /// Sends `body` as JSON to `path` with `method`, and returns the answer, whatever it is.
    async fn request_json<B: Serialize>(
        &self,
        method: Method,
        path: &str,
        body: &B,
    ) -> Result<Response, Error> {
        let url = format!("{}{path}", self.base_url);
        let body = serde_json::to_vec(body).expect("a request body always serializes");
        let request = self
            .http
            .request(method, url)
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        self.send(request).await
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

/// `text` as one segment of a path: every byte but the letters, the digits and `-._~`
/// percent-encoded, so that a space, a slash or a `#` stays part of it.
fn path_segment(text: &str) -> String {
    let mut segment = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            segment.push(char::from(byte));
        } else {
            segment.push_str(&format!("%{byte:02X}"));
        }
    }
    segment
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
