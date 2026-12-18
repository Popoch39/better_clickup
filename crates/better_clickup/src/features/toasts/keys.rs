//! The key of the toasts: Ctrl+Z, or ⌘Z on macOS, undoes the newest Undo toast, wherever the
//! keyboard is but in a text field, which takes the key to undo its typing.

use gpui_kit::{App, KeyBinding};

use super::state::Toasts;

/// Where the key undoes a toast: anywhere in the window (gpui-kit puts a root with a key context
/// around it) but in a text field. A binding with no context would outrank the field's own, which
/// is no deeper than the focused element.
const OUTSIDE_FIELD_KEY_CONTEXT: &str = "!Input";

gpui_kit::actions!(toasts, [UndoNewest]);

/// Binds the key of the toasts. Called once, at startup.
pub fn bind_toast_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        undo_keystroke(cx),
        UndoNewest,
        Some(OUTSIDE_FIELD_KEY_CONTEXT),
    )]);
    cx.on_action(|_: &UndoNewest, cx| {
        Toasts::global(cx).update(cx, |toasts, cx| toasts.undo_newest(cx));
    });
}

/// Ctrl+Z, or ⌘Z on macOS. Spelled out per platform: `KeyBinding::new` cannot read
/// `secondary-z`.
fn undo_keystroke(cx: &App) -> &'static str {
    if cx.platform_info().is_mac() {
        "cmd-z"
    } else {
        "ctrl-z"
    }
}
