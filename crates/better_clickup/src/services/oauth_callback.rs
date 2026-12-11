//! The end of the OAuth redirect: a listener on the loopback interface that the Gateway sends the
//! browser back to once the user has authorized the OAuth App, with a one-time code, or with why
//! there is none.
//!
//! It speaks just enough HTTP to read one browser request at a time and answer it with a short
//! page that sends the user back to the app.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;
use std::io;
use std::net::{Ipv4Addr, TcpListener as StdTcpListener};
use std::time::Duration;

use reqwest::Url;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

use crate::session::SignInError;

/// The port of the redirect URI. It is fixed because the Gateway sends the browser back to this
/// address only, so that it never hands a one-time code to another one.
pub const CALLBACK_PORT: u16 = 8919;
const CALLBACK_PATH: &str = "/callback";
/// The most a request head may weigh; a browser's is far smaller.
const MAX_REQUEST_HEAD: usize = 16 * 1024;
/// How long a connection may take to send its request, so that a silent one does not hold up
/// the redirect behind it.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// The `error` the Gateway sends back when the user did not authorize the OAuth App.
const ACCESS_DENIED: &str = "access_denied";
/// The `error` the Gateway sends back when ClickUp refused the sign-in.
const CLICKUP_REFUSED: &str = "clickup_refused";
/// The `error` the Gateway sends back when it has no OAuth App.
const OAUTH_UNAVAILABLE: &str = "oauth_unavailable";

/// Listens for the redirect of one authorization.
pub struct CallbackListener {
    listener: StdTcpListener,
}

impl CallbackListener {
    /// Starts listening on [`CALLBACK_PORT`] of the loopback interface.
    pub fn bind() -> io::Result<Self> {
        Self::bind_to(CALLBACK_PORT)
    }

    pub(crate) fn bind_to(port: u16) -> io::Result<Self> {
        let listener = StdTcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        // tokio takes the listener over on the runtime, which needs it non-blocking.
        listener.set_nonblocking(true)?;
        Ok(Self { listener })
    }

    /// The URI the browser comes back to. The Gateway sends it to the one of [`CALLBACK_PORT`];
    /// tests listen on other ports.
    #[cfg(test)]
    pub(crate) fn redirect_uri(&self) -> String {
        let port = self.port();
        format!("http://127.0.0.1:{port}{CALLBACK_PATH}")
    }

    #[cfg(test)]
    fn port(&self) -> u16 {
        self.listener
            .local_addr()
            .expect("a bound listener has an address")
            .port()
    }

    /// Waits for the browser to come back from the authorization that carries `state`, and
    /// gives the one-time code the Gateway sent along, or why there is none. Runs on the tokio
    /// runtime.
    ///
    /// A request for another path, or that carries another state, is answered and ignored: it
    /// is not the redirect of this authorization.
    pub async fn wait_for_code(self, state: &str) -> Result<String, SignInError> {
        let listener = TcpListener::from_std(self.listener).map_err(SignInError::Listen)?;
        loop {
            let (stream, _) = listener.accept().await.map_err(SignInError::Listen)?;
            if let Some(outcome) = answer(stream, state).await {
                return outcome;
            }
        }
    }
}

/// A fresh, unguessable `state` for one authorization, so that the listener only takes the
/// redirect of the authorization it started.
///
/// std seeds the keys of `RandomState` from the randomness of the operating system, and every
/// new one hashes differently: two hashes make 128 bits no other program can predict.
pub fn random_state() -> String {
    let half = || RandomState::new().hash_one(0_u8);
    format!("{:016x}{:016x}", half(), half())
}

/// What one request to the listener turned out to be.
enum Redirect {
    /// The redirect of this authorization: the one-time code the Gateway sent, or why there is
    /// none.
    Back(Result<String, SignInError>),
    /// Anything else, such as the icon the browser asks for.
    Other,
}

/// Reads one request and answers it. Gives the outcome of the sign-in when the request is the
/// redirect of this authorization; a connection that sends nothing readable gets no answer.
async fn answer(mut stream: TcpStream, state: &str) -> Option<Result<String, SignInError>> {
    let head = timeout(READ_TIMEOUT, read_head(&mut stream))
        .await
        .ok()?
        .ok()?;
    let redirect = read_redirect(&head, state);
    let (status, message) = match &redirect {
        Redirect::Back(Ok(_)) => ("200 OK", "You are signed in."),
        Redirect::Back(Err(SignInError::Denied)) => ("200 OK", "The sign-in was cancelled."),
        Redirect::Back(Err(_)) => ("200 OK", "The sign-in did not go through."),
        Redirect::Other => ("404 Not Found", "Nothing to see here."),
    };
    // The page only tells the user where to go next: the outcome stands whether it reaches the
    // browser or not.
    write_page(&mut stream, status, message).await.ok();
    match redirect {
        Redirect::Back(outcome) => Some(outcome),
        Redirect::Other => None,
    }
}

/// Reads the request line and the headers, up to the blank line that ends them. The whole head
/// is read, since closing a connection with unread data resets it instead of showing the page.
async fn read_head(stream: &mut TcpStream) -> io::Result<String> {
    let mut head = Vec::new();
    let mut chunk = [0; 1024];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
        if head.len() > MAX_REQUEST_HEAD {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request head too large",
            ));
        }
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        head.extend_from_slice(&chunk[..read]);
    }
    String::from_utf8(head).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Tells from its request line whether a request is the redirect of the authorization that
/// carries `state`.
fn read_redirect(head: &str, state: &str) -> Redirect {
    let mut request_line = head.lines().next().unwrap_or_default().split_whitespace();
    let (Some("GET"), Some(target)) = (request_line.next(), request_line.next()) else {
        return Redirect::Other;
    };
    let Ok(url) = Url::parse("http://127.0.0.1").and_then(|base| base.join(target)) else {
        return Redirect::Other;
    };
    if url.path() != CALLBACK_PATH || query_value(&url, "state").as_deref() != Some(state) {
        return Redirect::Other;
    }
    if let Some(error) = query_value(&url, "error") {
        return Redirect::Back(Err(failure(&error)));
    }
    match query_value(&url, "code") {
        Some(code) if !code.is_empty() => Redirect::Back(Ok(code)),
        _ => Redirect::Back(Err(SignInError::Denied)),
    }
}

/// The failure an `error` sent back by the Gateway stands for.
fn failure(error: &str) -> SignInError {
    match error {
        ACCESS_DENIED => SignInError::Denied,
        CLICKUP_REFUSED => SignInError::ClickupRefused,
        OAUTH_UNAVAILABLE => SignInError::OAuthUnavailable,
        _ => SignInError::GatewayFailed,
    }
}

fn query_value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

/// Answers with a page that shows `message` and sends the user back to the app.
async fn write_page(stream: &mut TcpStream, status: &str, message: &str) -> io::Result<()> {
    let body = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Better ClickUp</title>\
         <body style=\"margin:0;height:100vh;display:grid;place-items:center;\
         font-family:system-ui,sans-serif;text-align:center\">\
         <p>{message}<br>You can close this tab and go back to Better ClickUp.</p></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;
    use tokio::task::JoinHandle;

    use super::*;

    const STATE: &str = "TESTSTATE";

    /// A listener on a port the system picks, already waiting for the redirect, and its URI.
    fn waiting_listener() -> (JoinHandle<Result<String, SignInError>>, String) {
        let listener = CallbackListener::bind_to(0).expect("a local port is free");
        let redirect_uri = listener.redirect_uri();
        let waiting = tokio::spawn(listener.wait_for_code(STATE));
        (waiting, redirect_uri)
    }

    async fn status_of(url: &str) -> StatusCode {
        reqwest::get(url)
            .await
            .expect("the listener answers")
            .status()
    }

    #[tokio::test]
    async fn gives_the_code_of_the_redirect_that_carries_the_state() {
        let (waiting, redirect_uri) = waiting_listener();

        let status = status_of(&format!("{redirect_uri}?code=CODE&state={STATE}")).await;

        assert_eq!(status, StatusCode::OK);
        let outcome = waiting.await.expect("the listener does not panic");
        assert_eq!(outcome.ok().as_deref(), Some("CODE"));
    }

    #[tokio::test]
    async fn ignores_a_redirect_that_carries_another_state() {
        let (waiting, redirect_uri) = waiting_listener();

        let status = status_of(&format!("{redirect_uri}?code=FORGED&state=OTHER")).await;
        status_of(&format!("{redirect_uri}?code=CODE&state={STATE}")).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        let outcome = waiting.await.expect("the listener does not panic");
        assert_eq!(outcome.ok().as_deref(), Some("CODE"));
    }

    #[tokio::test]
    async fn ignores_a_request_for_another_path() {
        let (waiting, redirect_uri) = waiting_listener();
        let origin = redirect_uri.trim_end_matches(CALLBACK_PATH);

        let status = status_of(&format!("{origin}/favicon.ico")).await;
        status_of(&format!("{redirect_uri}?code=CODE&state={STATE}")).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        let outcome = waiting.await.expect("the listener does not panic");
        assert_eq!(outcome.ok().as_deref(), Some("CODE"));
    }

    #[tokio::test]
    async fn reports_a_denial_when_the_redirect_carries_no_code() {
        let (waiting, redirect_uri) = waiting_listener();

        status_of(&format!("{redirect_uri}?error=access_denied&state={STATE}")).await;

        let outcome = waiting.await.expect("the listener does not panic");
        assert!(matches!(outcome, Err(SignInError::Denied)), "{outcome:?}");
    }

    #[tokio::test]
    async fn reports_a_refusal_by_clickup_the_gateway_relays() {
        let (waiting, redirect_uri) = waiting_listener();

        status_of(&format!(
            "{redirect_uri}?error=clickup_refused&state={STATE}"
        ))
        .await;

        let outcome = waiting.await.expect("the listener does not panic");
        assert!(
            matches!(outcome, Err(SignInError::ClickupRefused)),
            "{outcome:?}"
        );
    }

    #[tokio::test]
    async fn reports_a_gateway_without_an_oauth_app() {
        let (waiting, redirect_uri) = waiting_listener();

        status_of(&format!(
            "{redirect_uri}?error=oauth_unavailable&state={STATE}"
        ))
        .await;

        let outcome = waiting.await.expect("the listener does not panic");
        assert!(
            matches!(outcome, Err(SignInError::OAuthUnavailable)),
            "{outcome:?}"
        );
    }

    #[tokio::test]
    async fn reports_any_other_failure_as_one_of_the_gateway() {
        let (waiting, redirect_uri) = waiting_listener();

        status_of(&format!(
            "{redirect_uri}?error=gateway_failed&state={STATE}"
        ))
        .await;

        let outcome = waiting.await.expect("the listener does not panic");
        assert!(
            matches!(outcome, Err(SignInError::GatewayFailed)),
            "{outcome:?}"
        );
    }

    #[tokio::test]
    async fn ignores_a_failure_that_carries_another_state() {
        let (waiting, redirect_uri) = waiting_listener();

        status_of(&format!("{redirect_uri}?error=clickup_refused&state=OTHER")).await;
        status_of(&format!("{redirect_uri}?code=CODE&state={STATE}")).await;

        let outcome = waiting.await.expect("the listener does not panic");
        assert_eq!(outcome.ok().as_deref(), Some("CODE"));
    }

    #[tokio::test]
    async fn frees_the_port_once_the_wait_is_cancelled() {
        let listener = CallbackListener::bind_to(0).expect("a local port is free");
        let port = listener.port();
        let waiting = tokio::spawn(listener.wait_for_code(STATE));
        tokio::task::yield_now().await;

        waiting.abort();
        let _ = waiting.await;

        assert!(CallbackListener::bind_to(port).is_ok());
    }

    #[test]
    fn names_the_loopback_address_and_callback_path_in_the_redirect_uri() {
        let listener = CallbackListener::bind_to(0).expect("a local port is free");

        let expected = format!("http://127.0.0.1:{}/callback", listener.port());
        assert_eq!(listener.redirect_uri(), expected);
    }

    #[test]
    fn makes_a_different_state_for_every_authorization() {
        let (first, second) = (random_state(), random_state());

        assert_ne!(first, second);
        assert_eq!(first.len(), 32);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
}
