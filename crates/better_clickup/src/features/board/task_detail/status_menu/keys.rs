//! The keys that drive the status menu while it is open: the arrows move the highlight, Enter
//! moves the Task to the Status highlighted.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel of the status menu.
pub(super) const KEY_CONTEXT: &str = "StatusMenu";

gpui_kit::actions!(
    status_menu,
    [
        /// Moves the highlight one Status down.
        HighlightNext,
        /// Moves the highlight one Status up.
        HighlightPrevious,
        /// Moves the Task to the Status highlighted.
        PickHighlighted,
    ]
);

/// Binds the keys of the status menu. Called once, at startup.
pub fn bind_status_menu_keys(cx: &mut App) {
    // The search field has the focus while the menu is open: a single-line field passes the
    // arrows and Enter on to the panel around it.
    cx.bind_keys([
        KeyBinding::new("down", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", PickHighlighted, Some(KEY_CONTEXT)),
    ]);
}
