//! The keys of the Command palette: the shortcut that opens and closes it from anywhere, and the
//! keys that drive it while it is open.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel, where the keys that drive the open palette apply.
pub(super) const KEY_CONTEXT: &str = "CommandPalette";

gpui_kit::actions!(
    command_palette,
    [
        /// Opens the Command palette, or closes it when it is open.
        Toggle,
        /// Closes the Command palette without a choice.
        Dismiss,
        /// Goes to the highlighted result.
        Confirm,
        /// Moves the highlight one result down.
        HighlightNext,
        /// Moves the highlight one result up.
        HighlightPrevious,
    ]
);

/// Binds the keys of the Command palette. Called once, at startup.
pub fn bind_command_palette_keys(cx: &mut App) {
    cx.bind_keys([
        // In no key context: a keystroke is dispatched from the window itself while nothing has
        // the focus, above every key context, and the shortcut has to work there too.
        KeyBinding::new(toggle_keystroke(cx), Toggle, None),
        // The field has the focus while the palette is open. It leaves these keys to the
        // panel around it: a single-line field does nothing with the arrows, and passes
        // Escape, Enter, Tab and Shift-Tab on. The panel sits deeper than the root, so Tab
        // moves the highlight here instead of the focus.
        KeyBinding::new("escape", Dismiss, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", Confirm, Some(KEY_CONTEXT)),
        KeyBinding::new("down", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", HighlightPrevious, Some(KEY_CONTEXT)),
    ]);
}

/// The shortcut of the platform, as a key cap shows it.
pub fn shortcut_label(cx: &App) -> &'static str {
    if cx.platform_info().is_mac() {
        "\u{2318}K"
    } else {
        "Ctrl K"
    }
}

/// ⌘K on macOS, Ctrl+K on Linux and Windows. Spelled out per platform: `KeyBinding::new`
/// cannot read `secondary-k`, which only a keymap loaded for a platform resolves.
fn toggle_keystroke(cx: &App) -> &'static str {
    if cx.platform_info().is_mac() {
        "cmd-k"
    } else {
        "ctrl-k"
    }
}
