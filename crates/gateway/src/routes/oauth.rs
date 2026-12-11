//! Signing in through ClickUp OAuth: the Gateway sends the browser to ClickUp with a state,
//! receives it back with a code, exchanges that code with the client secret, then sends the
//! browser to the app's loopback listener with a one-time code the app exchanges for a Session
//! Token.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use reqwest::Url;
use serde::Deserialize;

use crate::oauth::{Granted, OAuthSignIns, random_secret};
use crate::short_lived::Full;
use crate::state::AppState;

/// The loopback listener of the app the browser goes back to (ADR 0002). It is fixed, so that
/// nobody can make the Gateway hand a one-time code to another address.
const APP_REDIRECT_URI: &str = "http://127.0.0.1:8919/callback";
/// The longest state the app may give; the app's own are 32 characters.
const MAX_APP_STATE_LENGTH: usize = 128;
const NO_APP_STATE: &str = "This sign-in does not come from Better ClickUp. Start it from the app.";
const UNKNOWN_STATE: &str =
    "This sign-in was not started by the Gateway, or it expired. Start it again from the app.";

/// What the app opens the sign-in with.
#[derive(Deserialize)]
pub(crate) struct SignInStart {
    /// The state the app checks when the browser comes back to its listener.
    state: Option<String>,
}

/// What ClickUp sends the browser back to the Gateway with.
#[derive(Deserialize)]
pub(crate) struct Authorization {
    code: Option<String>,
    state: Option<String>,
}

/// Why an OAuth sign-in ended without a one-time code.
enum Failure {
    /// The user did not authorize the OAuth App.
    Denied,
    /// ClickUp refused the code, or the OAuth App.
    ClickupRefused,
    /// The Gateway has no OAuth App.
    Unavailable,
    /// The Gateway could not reach ClickUp, or failed on its own side.
    GatewayFailed,
}

impl Failure {
    /// The `error` the app reads on its loopback listener.
    fn code(&self) -> &'static str {
        match self {
            Self::Denied => "access_denied",
            Self::ClickupRefused => "clickup_refused",
            Self::Unavailable => "oauth_unavailable",
            Self::GatewayFailed => "gateway_failed",
        }
    }
}

/// Sends the browser to the ClickUp page where the user authorizes the OAuth App, with a state
/// of the Gateway's own that stands for the app's.
pub(crate) async fn start(
    State(state): State<Arc<AppState>>,
    Query(start): Query<SignInStart>,
) -> Response {
    let Some(app_state) = start
        .state
        .filter(|app_state| !app_state.is_empty() && app_state.len() <= MAX_APP_STATE_LENGTH)
    else {
        return (StatusCode::BAD_REQUEST, NO_APP_STATE).into_response();
    };
    match authorization_url(&state.oauth, &app_state) {
        Ok(url) => Redirect::to(&url).into_response(),
        Err(failure) => back_to_app(Err(failure), &app_state),
    }
}

/// The ClickUp authorization page for a new authorization, recorded for `app_state`.
fn authorization_url(oauth: &OAuthSignIns, app_state: &str) -> Result<String, Failure> {
    let client = oauth.client.as_ref().ok_or(Failure::Unavailable)?;
    let state = random_secret();
    oauth
        .authorizations
        .keep(state.clone(), app_state.to_owned())
        .map_err(too_many_sign_ins)?;
    Ok(client.app.authorization_url(&client.redirect_url, &state))
}

/// Receives the browser back from ClickUp. A state the Gateway did not send, or sent once
/// already, is refused; otherwise the browser goes back to the app with a one-time code, or with
/// why there is none.
pub(crate) async fn come_back(
    State(state): State<Arc<AppState>>,
    Query(authorization): Query<Authorization>,
) -> Response {
    let app_state = authorization
        .state
        .and_then(|sent| state.oauth.authorizations.take(&sent));
    let Some(app_state) = app_state else {
        return (StatusCode::BAD_REQUEST, UNKNOWN_STATE).into_response();
    };
    let outcome = match authorization.code.filter(|code| !code.is_empty()) {
        Some(code) => issue_one_time_code(&state, &code).await,
        None => Err(Failure::Denied),
    };
    back_to_app(outcome, &app_state)
}

/// Exchanges ClickUp's `code` for an Access Token, learns its Authorized User, and keeps both
/// under a new one-time code, the Access Token sealed.
async fn issue_one_time_code(state: &AppState, code: &str) -> Result<String, Failure> {
    let client = state.oauth.client.as_ref().ok_or(Failure::Unavailable)?;
    let access_token = client
        .app
        .exchange_code(code, Some(&state.clickup_base_url))
        .await
        .map_err(clickup_failure)?;
    let user_id = authorized_user_id(state, &access_token).await?;
    // The credential is kept in the form ClickUp takes it as an `Authorization` value.
    let sealed_credential = state
        .cipher
        .seal(&format!("Bearer {access_token}"))
        .map_err(|error| {
            tracing::error!(%error, "could not encrypt an Access Token");
            Failure::GatewayFailed
        })?;
    let one_time_code = random_secret();
    let granted = Granted {
        user_id,
        sealed_credential,
    };
    state
        .oauth
        .one_time_codes
        .keep(one_time_code.clone(), granted)
        .map_err(too_many_sign_ins)?;
    Ok(one_time_code)
}

/// The ClickUp id of the Authorized User of `access_token`.
async fn authorized_user_id(state: &AppState, access_token: &str) -> Result<String, Failure> {
    let clickup = clickup::Client::with_access_token(access_token, Some(&state.clickup_base_url))
        .map_err(clickup_failure)?;
    let user = clickup.authorized_user().await.map_err(clickup_failure)?;
    Ok(user.id)
}

/// How a failure of ClickUp during the sign-in is told to the app.
fn clickup_failure(error: clickup::Error) -> Failure {
    match error {
        clickup::Error::Unauthorized => Failure::ClickupRefused,
        clickup::Error::Api { status, .. } if (400..500).contains(&status) => {
            Failure::ClickupRefused
        }
        error => {
            tracing::warn!(%error, "ClickUp failed during an OAuth sign-in");
            Failure::GatewayFailed
        }
    }
}

fn too_many_sign_ins(_: Full) -> Failure {
    tracing::warn!("too many OAuth sign-ins under way");
    Failure::GatewayFailed
}

/// Sends the browser to the app's loopback listener with `app_state`, and the one-time code or
/// why there is none.
fn back_to_app(outcome: Result<String, Failure>, app_state: &str) -> Response {
    let outcome = match &outcome {
        Ok(one_time_code) => ("code", one_time_code.as_str()),
        Err(failure) => ("error", failure.code()),
    };
    let url = Url::parse_with_params(APP_REDIRECT_URI, [outcome, ("state", app_state)])
        .expect("the redirect URI of the app is a valid URL");
    Redirect::to(url.as_str()).into_response()
}
