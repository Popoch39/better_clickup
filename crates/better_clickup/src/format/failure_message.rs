//! What to tell the user when a call to ClickUp fails.

use std::io::ErrorKind;
use std::time::SystemTime;

use clickup::Error;
use gpui_kit::SharedString;

use crate::services::CALLBACK_PORT;
use crate::session::SignInError;

/// The message for a failed call, per kind of failure.
pub fn failure_message(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => {
            "ClickUp no longer accepts this sign-in. Sign out and sign in again.".into()
        }
        Error::Transport(_) => "Could not reach ClickUp. Check your network connection.".into(),
        Error::RateLimited { reset_at } => {
            let wait = reset_at.and_then(|at| at.duration_since(SystemTime::now()).ok());
            match wait {
                Some(wait) => format!(
                    "ClickUp rate limit reached. Try again in {} s.",
                    wait.as_secs().max(1)
                )
                .into(),
                None => "ClickUp rate limit reached. Try again in a moment.".into(),
            }
        }
        Error::Api { .. } | Error::Decode(_) => error.to_string().into(),
    }
}

/// The message for a failed call made on a valid sign-in, where a refusal is about what the call
/// reached, told by `denied`, not about the token.
fn failure_message_denying(error: &Error, denied: &'static str) -> SharedString {
    match error {
        Error::Unauthorized => denied.into(),
        _ => failure_message(error),
    }
}

/// The message for a failed sign-in.
pub fn sign_in_failure_message(error: &SignInError) -> SharedString {
    match error {
        SignInError::Listen(error) if error.kind() == ErrorKind::AddrInUse => format!(
            "Port {CALLBACK_PORT} is in use, so ClickUp cannot send the browser back here. \
             Close what uses it and try again."
        )
        .into(),
        SignInError::Listen(error) => {
            format!("Could not wait for ClickUp to send the browser back: {error}.").into()
        }
        SignInError::Denied => "Better ClickUp was not authorized in the browser.".into(),
        SignInError::RejectedToken => "ClickUp rejected this Personal API Token.".into(),
        SignInError::Clickup(Error::Unauthorized) => {
            "ClickUp refused the sign-in. Check the client id and secret of the OAuth App.".into()
        }
        SignInError::Clickup(error) => failure_message(error),
    }
}

/// The message for a failure to list the Spaces of one Workspace.
///
/// The Access Token opened the Session and listed the Workspaces, so a refusal here is about
/// this Workspace, not about the token.
pub fn spaces_failure_message(error: &Error) -> SharedString {
    failure_message_denying(
        error,
        "ClickUp denied access to the Spaces of this Workspace.",
    )
}

/// The message for a failure to load the board of a List.
///
/// As for the content of a Space, a refusal here is about this List, not about the token.
pub fn board_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied access to this List.")
}

/// The message for a move of a Task that ClickUp refused.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn move_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied moving this Task.")
}

/// The message for a failure to load the Comments of a Task.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn comments_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied access to the Comments of this Task.")
}

/// The message for a failure to load the content of one Space.
///
/// As for the Spaces of a Workspace, a refusal here is about this Space, not about the token.
pub fn space_content_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied access to the content of this Space.")
}
