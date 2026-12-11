//! Signing in to the Gateway, which keeps the ClickUp credential and answers with a Session
//! Token: with a Personal API Token, or through ClickUp OAuth, where the Gateway hands the app a
//! one-time code once the user has authorized the OAuth App.

use reqwest::header::CONTENT_TYPE;
use serde::Serialize;

use crate::client::{http_client, read};
use crate::error::Error;
use crate::wire;

/// The route of the Gateway that starts a Session with a Personal API Token.
const PERSONAL_API_TOKEN_SIGN_IN_PATH: &str = "/sign-in/personal-api-token";
/// The route of the Gateway the browser opens to sign in through ClickUp OAuth.
const OAUTH_SIGN_IN_PATH: &str = "/sign-in/oauth";
/// The route of the Gateway that starts a Session with a one-time code.
const ONE_TIME_CODE_SIGN_IN_PATH: &str = "/sign-in/one-time-code";

/// Signs in to the Gateway at `gateway_url` with a Personal API Token, and returns the Session
/// Token to build a [`Client`](crate::Client) with.
///
/// # Errors
///
/// Any [`Error`]. [`Error::Unauthorized`] when ClickUp refuses the Personal API Token.
pub async fn sign_in_with_personal_api_token(
    gateway_url: &str,
    personal_api_token: &str,
) -> Result<String, Error> {
    let request = wire::PersonalApiTokenSignIn { personal_api_token };
    start_session(
        &format!("{gateway_url}{PERSONAL_API_TOKEN_SIGN_IN_PATH}"),
        &request,
    )
    .await
}

/// The page of the Gateway at `gateway_url` the browser opens to sign in through ClickUp OAuth.
/// The Gateway sends the browser to ClickUp, then back to the app's loopback listener with
/// `state` and a one-time code for [`sign_in_with_one_time_code`], or with an `error`.
///
/// # Errors
///
/// [`Error::Transport`] when `gateway_url` is not a URL.
pub fn oauth_sign_in_url(gateway_url: &str, state: &str) -> Result<String, Error> {
    let request = http_client()?
        .get(format!("{gateway_url}{OAUTH_SIGN_IN_PATH}"))
        .query(&[("state", state)])
        .build()
        .map_err(Error::Transport)?;
    Ok(request.url().to_string())
}

/// Signs in to the Gateway at `gateway_url` with the one-time code it sent the app at the end of
/// an OAuth sign-in, and returns the Session Token to build a [`Client`](crate::Client) with.
///
/// # Errors
///
/// Any [`Error`]. [`Error::Unauthorized`] when the code is unknown, used already or expired.
pub async fn sign_in_with_one_time_code(
    gateway_url: &str,
    one_time_code: &str,
) -> Result<String, Error> {
    let request = wire::OneTimeCodeSignIn { one_time_code };
    start_session(
        &format!("{gateway_url}{ONE_TIME_CODE_SIGN_IN_PATH}"),
        &request,
    )
    .await
}

/// Sends `request` to the sign-in route at `url`, and reads the Session Token of the answer.
async fn start_session(url: &str, request: &impl Serialize) -> Result<String, Error> {
    let body = serde_json::to_vec(request).expect("a sign-in request always serializes");
    let response = http_client()?
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(Error::Transport)?;
    let session: wire::SessionStarted = read(response).await?;
    Ok(session.session_token)
}
