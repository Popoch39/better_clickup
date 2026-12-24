//! What to tell the user when a call to ClickUp fails.

use std::io::ErrorKind;
use std::time::SystemTime;

use clickup::Error;
use gpui_kit::SharedString;

use crate::services::CALLBACK_PORT;
use crate::session::SignInError;

/// A request that cannot be sent did not reach ClickUp.
const CLICKUP_UNREACHABLE: &str = "Could not reach ClickUp. Check your network connection.";

/// The message for a failed call, per kind of failure.
pub fn failure_message(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => {
            "ClickUp no longer accepts this sign-in. Sign out and sign in again.".into()
        }
        Error::Transport(_) => CLICKUP_UNREACHABLE.into(),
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
            "ClickUp refused the sign-in. Try again.".into()
        }
        SignInError::OAuthUnavailable => {
            "No OAuth App is set up to sign in through ClickUp. Sign in with a Personal API Token."
                .into()
        }
        SignInError::Clickup(error) => failure_message(error),
        SignInError::SessionEnded => "Your Session ended. Sign in again.".into(),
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

/// The message for a change of the priority or the assignees of a Task that ClickUp refused.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn change_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied changing this Task.")
}

/// The message for Tasks changed at once that ClickUp refused to change.
pub fn bulk_change_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied changing these Tasks.")
}

/// The message for a Task ClickUp refused to create.
///
/// The board of the List loaded, so a refusal here is about this List, not about the token.
pub fn create_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied creating a Task in this List.")
}

/// The message for a Task ClickUp refused to archive.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn archive_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied archiving this Task.")
}

/// The message for a Task ClickUp refused to delete.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn delete_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied deleting this Task.")
}

/// The message for a file ClickUp refused to attach to a Task.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn attach_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied attaching a file to this Task.")
}

/// The message for a Comment ClickUp refused to post.
///
/// The Comments of the Task loaded, so a refusal here is about this Task, not about the token.
pub fn comment_post_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied commenting on this Task.")
}

/// The message for a reply ClickUp refused to post in the thread of a Comment.
///
/// The replies of the Comment loaded, so a refusal here is about this thread, not about the
/// token.
pub fn reply_post_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied replying to this Comment.")
}

/// The message for a Comment ClickUp refused to delete.
///
/// The Comments of the Task loaded, so a refusal here is about this Comment, not about the token.
pub fn comment_delete_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied deleting this Comment.")
}

/// The message for a failure to edit a Comment.
pub fn comment_edit_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied editing this Comment.")
}

/// The message for a failure to load the Comments of a Task.
///
/// The board of the List loaded, so a refusal here is about this Task, not about the token.
pub fn comments_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied access to the Comments of this Task.")
}

/// The message for a failure to load the replies of a Comment.
pub fn replies_failure_message(error: &Error) -> SharedString {
    failure_message_denying(
        error,
        "ClickUp denied access to the replies of this Comment.",
    )
}

/// The message for a failure to load the content of one Space.
///
/// As for the Spaces of a Workspace, a refusal here is about this Space, not about the token.
pub fn space_content_failure_message(error: &Error) -> SharedString {
    failure_message_denying(error, "ClickUp denied access to the content of this Space.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A failure to send a request, as when ClickUp cannot be reached.
    fn unreachable() -> Error {
        let error = reqwest::Client::new()
            .get("not a URL")
            .build()
            .expect_err("a request needs a URL");
        Error::Transport(error)
    }

    #[test]
    fn says_clickup_cannot_be_reached_when_a_request_cannot_be_sent() {
        assert_eq!(
            failure_message(&unreachable()),
            "Could not reach ClickUp. Check your network connection."
        );
    }

    #[test]
    fn says_clickup_cannot_be_reached_when_signing_in() {
        let failed = SignInError::Clickup(unreachable());

        assert_eq!(
            sign_in_failure_message(&failed),
            "Could not reach ClickUp. Check your network connection."
        );
    }

    #[test]
    fn says_clickup_refused_an_oauth_sign_in() {
        assert_eq!(
            sign_in_failure_message(&SignInError::Clickup(Error::Unauthorized)),
            "ClickUp refused the sign-in. Try again."
        );
    }

    #[test]
    fn points_to_the_personal_api_token_without_an_oauth_app() {
        assert_eq!(
            sign_in_failure_message(&SignInError::OAuthUnavailable),
            "No OAuth App is set up to sign in through ClickUp. Sign in with a Personal API Token."
        );
    }

    #[test]
    fn asks_to_sign_in_again_once_the_session_ended() {
        assert_eq!(
            sign_in_failure_message(&SignInError::SessionEnded),
            "Your Session ended. Sign in again."
        );
    }
}
