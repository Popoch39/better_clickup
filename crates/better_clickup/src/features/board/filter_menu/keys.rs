//! The keys that drive the Filter menu while it is open: the arrows move the highlight, Enter
//! picks the criterion highlighted or takes it off.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel of the Filter menu.
pub(super) const KEY_CONTEXT: &str = "FilterMenu";

gpui_kit::actions!(
    filter_menu,
    [
        /// Moves the highlight one criterion down.
        HighlightNext,
        /// Moves the highlight one criterion up.
        HighlightPrevious,
        /// Picks the criterion highlighted, or takes it off.
        ToggleHighlighted,
    ]
);

/// Binds the keys of the Filter menu. Called once, at startup.
pub fn bind_filter_menu_keys(cx: &mut App) {
    // As in the tag menu, the search field passes the arrows and Enter on to the panel around it.
    cx.bind_keys([
        KeyBinding::new("down", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", ToggleHighlighted, Some(KEY_CONTEXT)),
    ]);
}
