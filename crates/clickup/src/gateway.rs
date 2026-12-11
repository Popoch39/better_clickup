//! Signing in to the Gateway, which keeps the ClickUp credential and answers with a Session
//! Token.

use reqwest::header::CONTENT_TYPE;

use crate::client::{http_client, read};
use crate::error::Error;
use crate::wire;

/// The route of the Gateway that starts a Session with a Personal API Token.
const PERSONAL_API_TOKEN_SIGN_IN_PATH: &str = "/sign-in/personal-api-token";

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
    let body = serde_json::to_vec(&request).expect("a sign-in request always serializes");
    let response = http_client()?
        .post(format!("{gateway_url}{PERSONAL_API_TOKEN_SIGN_IN_PATH}"))
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(Error::Transport)?;
    let session: wire::SessionStarted = read(response).await?;
    Ok(session.session_token)
}
