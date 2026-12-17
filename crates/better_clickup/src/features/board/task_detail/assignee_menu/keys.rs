//! The keys that drive the assignee menu while it is open: the arrows move the highlight, Enter
//! assigns the person highlighted or unassigns them.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel of the assignee menu.
pub(super) const KEY_CONTEXT: &str = "AssigneeMenu";

gpui_kit::actions!(
    assignee_menu,
    [
        /// Moves the highlight one person down.
        HighlightNext,
        /// Moves the highlight one person up.
        HighlightPrevious,
        /// Assigns the person highlighted, or unassigns them.
        ToggleHighlighted,
    ]
);

/// Binds the keys of the assignee menu. Called once, at startup.
pub fn bind_assignee_menu_keys(cx: &mut App) {
    // The search field has the focus while the menu is open: a single-line field passes the
    // arrows and Enter on to the panel around it, which sits deeper than the popover and so takes
    // Enter from it.
    cx.bind_keys([
        KeyBinding::new("down", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", ToggleHighlighted, Some(KEY_CONTEXT)),
    ]);
}
