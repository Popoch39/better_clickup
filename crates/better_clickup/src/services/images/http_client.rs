//! The HTTP client gpui loads remote images with, such as the avatar of a Space.
//!
//! gpui ships no HTTP client, so this one sends its requests with reqwest on the runtime of the
//! bridge. It is separate from the ClickUp client and knows no credential, so an image request
//! never carries one. It keeps nothing: there is no cache.

use std::pin::Pin;
use std::time::Duration;

use anyhow::{Context as _, anyhow};
use gpui_kit::http_client::http::HeaderValue;
use gpui_kit::http_client::{AsyncBody, HttpClient, Inner, Request, RequestTimeout, Response, Url};
use tokio::runtime::Handle;

/// Applies when a request does not ask for a timeout of its own.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

type Sent = Pin<Box<dyn Future<Output = anyhow::Result<Response<AsyncBody>>> + Send>>;

pub struct ImageHttpClient {
    http: reqwest::Client,
    runtime: Handle,
}

impl ImageHttpClient {
    /// Builds a client whose requests run on `runtime`.
    pub fn new(runtime: Handle) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .context("cannot set up the HTTP client for images")?;
        Ok(Self { http, runtime })
    }
}

impl HttpClient for ImageHttpClient {
    fn user_agent(&self) -> Option<&HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(&self, request: Request<AsyncBody>) -> Sent {
        let (parts, body) = request.into_parts();
        let mut outgoing = self
            .http
            .request(parts.method, parts.uri.to_string())
            .headers(parts.headers);
        if let Some(RequestTimeout(timeout)) = parts.extensions.get() {
            outgoing = outgoing.timeout(*timeout);
        }
        let runtime = self.runtime.clone();
        Box::pin(async move {
            let outgoing = match body.0 {
                Inner::Empty => outgoing,
                Inner::Bytes(bytes) => outgoing.body(bytes.into_inner()),
                Inner::AsyncReader(_) => {
                    return Err(anyhow!("streamed request bodies are not supported"));
                }
            };
            // The whole exchange runs on tokio, which reqwest needs; gpui only awaits its end.
            let exchange = runtime.spawn(async move {
                let incoming = outgoing.send().await?;
                let status = incoming.status();
                let headers = incoming.headers().clone();
                let bytes = incoming.bytes().await?;
                Ok::<_, reqwest::Error>((status, headers, bytes))
            });
            let (status, headers, bytes) = exchange
                .await
                .context("the image request did not run to its end")??;
            let mut response = Response::new(AsyncBody::from_bytes(bytes));
            *response.status_mut() = status;
            *response.headers_mut() = headers;
            Ok(response)
        })
    }
}
