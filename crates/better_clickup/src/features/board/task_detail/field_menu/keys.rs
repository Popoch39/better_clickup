//! The keys that drive the menu of the options of a Custom Field while it is open: the arrows move
//! the highlight, Enter picks the option highlighted.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel of the menu.
pub(super) const KEY_CONTEXT: &str = "FieldChoiceMenu";

gpui_kit::actions!(
    field_choice_menu,
    [
        /// Moves the highlight one option down.
        HighlightNext,
        /// Moves the highlight one option up.
        HighlightPrevious,
        /// Picks the option highlighted, or takes it off.
        PickHighlighted,
    ]
);

/// Binds the keys of the menu of the options of a Custom Field. Called once, at startup.
pub fn bind_field_menu_keys(cx: &mut App) {
    // As in the tag menu, the search field passes the arrows and Enter on to the panel around it.
    cx.bind_keys([
        KeyBinding::new("down", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", PickHighlighted, Some(KEY_CONTEXT)),
    ]);
}
