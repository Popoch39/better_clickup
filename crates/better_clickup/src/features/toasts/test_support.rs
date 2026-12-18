//! What the tests of the toasts, and of the features that show them, share.

use std::sync::Arc;

use clickup::Client;
use gpui_kit::{App, Entity};

use super::{Toasts, newest_undo_toast};
use crate::services::RuntimeBridge;

/// A ClickUp URL nothing listens at: the requests a test sends never get an answer.
const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

/// A client whose requests never get an answer: a test replays ClickUp's answers itself.
pub(crate) fn silent_client() -> Arc<Client> {
    let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
        .expect("the client builds");
    Arc::new(client)
}

/// The toasts of an app whose requests never get an answer: a test replays ClickUp's answers
/// with the `finish_*` methods of [`Toasts`].
pub(crate) fn silent_toasts(cx: &mut App) -> Entity<Toasts> {
    RuntimeBridge::silent()
        .expect("the runtime starts")
        .install(cx);
    Toasts::global(cx)
}

/// Undoes the newest Undo toast of the app, as its Undo button does.
pub(crate) fn undo_newest_toast(cx: &mut App) {
    let id = newest_undo_toast(cx).expect("an Undo toast shows");
    Toasts::global(cx).update(cx, |toasts, cx| toasts.undo(id, cx));
}

/// Closes the newest Undo toast of the app, as its close button does.
pub(crate) fn close_newest_undo_toast(cx: &mut App) {
    let id = newest_undo_toast(cx).expect("an Undo toast shows");
    Toasts::global(cx).update(cx, |toasts, cx| toasts.dismiss(id, cx));
}
