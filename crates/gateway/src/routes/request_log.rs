//! A log line for each request the Gateway answers.

use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

/// Logs the method, the path and the status of each request, and how long the Gateway took to
/// answer it. The query is left out, since the OAuth callback carries a code in it. For a stream
/// of Change notices, the time is the time to open it.
pub(crate) async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let started = Instant::now();
    let response = next.run(request).await;
    tracing::info!(
        %method,
        %path,
        status = response.status().as_u16(),
        elapsed_ms = started.elapsed().as_millis(),
        "answered a request"
    );
    response
}
