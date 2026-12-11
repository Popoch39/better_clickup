//! The stream of Change notices of a Workspace, which only the Gateway serves: Server-Sent
//! Events, one per notice, with keep-alive comments in between.

use std::time::Duration;

use reqwest::Response;
use reqwest::header::{ACCEPT, AUTHORIZATION};

use crate::error::{ChangeNoticesError, Error};
use crate::model::ChangeNotice;
use crate::wire;

use super::{Client, failure, rate_limit_reset};

/// The `ECODE` of the Gateway's answer when it has no public URL, so cannot push.
const PUSH_UNAVAILABLE_ECODE: &str = "GATEWAY_PUSH_UNAVAILABLE";
/// The longest silence of a healthy stream. The Gateway sends a keep-alive every 15 seconds, so a
/// longer silence means the connection is gone without having been closed.
const STREAM_SILENCE_LIMIT: Duration = Duration::from_secs(45);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// What ends one event of the stream.
const EVENT_END: &[u8] = b"\n\n";

impl Client {
    /// Opens the stream of Change notices of the Workspace `workspace_id`, for a client built
    /// with [`Client::with_session_token`]. The Gateway registers the webhook it needs at ClickUp.
    ///
    /// # Errors
    ///
    /// [`ChangeNoticesError::PushUnavailable`] when the Gateway cannot receive webhooks, so
    /// cannot push; any other failure as [`ChangeNoticesError::Request`].
    pub async fn change_notices(
        &self,
        workspace_id: &str,
    ) -> Result<ChangeNotices, ChangeNoticesError> {
        let response = stream_http_client()?
            .get(format!(
                "{}/workspaces/{workspace_id}/change-notices",
                self.base_url
            ))
            .header(AUTHORIZATION, self.authorization.clone())
            .header(ACCEPT, "text/event-stream")
            .send()
            .await
            .map_err(Error::Transport)?;
        if !response.status().is_success() {
            return Err(refusal(response).await);
        }
        Ok(ChangeNotices {
            response,
            pending: Vec::new(),
        })
    }
}

/// An open stream of Change notices, read one notice at a time with [`ChangeNotices::next`].
pub struct ChangeNotices {
    response: Response,
    /// What arrived of the events not read yet.
    pending: Vec<u8>,
}

impl ChangeNotices {
    /// Waits for the next Change notice. `None` means the stream dropped: it was closed, broke,
    /// or stayed silent too long; open it again to go on.
    pub async fn next(&mut self) -> Option<ChangeNotice> {
        loop {
            while let Some(event) = self.take_event() {
                if let Some(notice) = notice_of(&event) {
                    return Some(notice);
                }
            }
            match self.response.chunk().await {
                Ok(Some(chunk)) => self.pending.extend_from_slice(&chunk),
                Ok(None) | Err(_) => return None,
            }
        }
    }

    /// Removes the first complete event from what arrived, if one has.
    fn take_event(&mut self) -> Option<Vec<u8>> {
        let end = self
            .pending
            .windows(EVENT_END.len())
            .position(|window| window == EVENT_END)?;
        Some(self.pending.drain(..end + EVENT_END.len()).collect())
    }
}

/// The Change notice an event carries in its `data` lines. A keep-alive has none, and an event
/// this client does not understand is skipped.
fn notice_of(event: &[u8]) -> Option<ChangeNotice> {
    let event = std::str::from_utf8(event).ok()?;
    let data: Vec<&str> = event
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|data| data.strip_prefix(' ').unwrap_or(data))
        .collect();
    let notice: wire::WireChangeNotice = serde_json::from_str(&data.join("\n")).ok()?;
    Some(notice.into())
}

/// Why the Gateway refused to open the stream.
async fn refusal(response: Response) -> ChangeNoticesError {
    let status = response.status();
    let reset_at = rate_limit_reset(response.headers());
    let body = match response.bytes().await {
        Ok(body) => body,
        Err(error) => return Error::Transport(error).into(),
    };
    match failure(status, reset_at, &body) {
        Error::Api {
            code: Some(code), ..
        } if code == PUSH_UNAVAILABLE_ECODE => ChangeNoticesError::PushUnavailable,
        error => error.into(),
    }
}

/// The HTTP client of a stream: no limit on its whole length, only on its silences.
fn stream_http_client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(STREAM_SILENCE_LIMIT)
        .build()
        .map_err(Error::Transport)
}
