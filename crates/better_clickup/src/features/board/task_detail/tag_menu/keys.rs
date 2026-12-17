//! The keys that drive the tag menu while it is open: the arrows move the highlight, Enter gives
//! the Task the tag highlighted or takes it off.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel of the tag menu.
pub(super) const KEY_CONTEXT: &str = "TagMenu";

gpui_kit::actions!(
    tag_menu,
    [
        /// Moves the highlight one tag down.
        HighlightNext,
        /// Moves the highlight one tag up.
        HighlightPrevious,
        /// Gives the Task the tag highlighted, or takes it off.
        ToggleHighlighted,
    ]
);

/// Binds the keys of the tag menu. Called once, at startup.
pub fn bind_tag_menu_keys(cx: &mut App) {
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
