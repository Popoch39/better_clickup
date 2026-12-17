//! The keys that drive the priority menu while it is open: the arrows move the highlight, Enter
//! picks it, and Ctrl (⌘ on macOS) with a digit picks a level at once, as in ClickUp.

use gpui_kit::{App, KeyBinding, SharedString};

use super::choices::Choice;

/// The key context of the panel of the priority menu.
pub(super) const KEY_CONTEXT: &str = "PriorityMenu";

gpui_kit::actions!(
    priority_menu,
    [
        /// Moves the highlight one choice down.
        HighlightNext,
        /// Moves the highlight one choice up.
        HighlightPrevious,
        /// Picks the highlighted choice.
        PickHighlighted,
        /// Makes the Task urgent.
        PickUrgent,
        /// Gives the Task a high priority.
        PickHigh,
        /// Gives the Task a normal priority.
        PickNormal,
        /// Gives the Task a low priority.
        PickLow,
        /// Clears the priority of the Task.
        ClearPriority,
    ]
);

/// Binds the keys of the priority menu. Called once, at startup.
pub fn bind_priority_menu_keys(cx: &mut App) {
    let [urgent, high, normal, low, clear] = digit_keystrokes(cx);
    // The search field has the focus while the menu is open: a single-line field passes the
    // arrows and Enter on to the panel around it.
    cx.bind_keys([
        KeyBinding::new("down", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HighlightNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", HighlightPrevious, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", PickHighlighted, Some(KEY_CONTEXT)),
        KeyBinding::new(urgent, PickUrgent, Some(KEY_CONTEXT)),
        KeyBinding::new(high, PickHigh, Some(KEY_CONTEXT)),
        KeyBinding::new(normal, PickNormal, Some(KEY_CONTEXT)),
        KeyBinding::new(low, PickLow, Some(KEY_CONTEXT)),
        KeyBinding::new(clear, ClearPriority, Some(KEY_CONTEXT)),
    ]);
}

/// The shortcut of `choice`, as its row shows it.
pub(super) fn shortcut_label(choice: Choice, mac: bool) -> SharedString {
    let digit = choice.digit();
    if mac {
        format!("\u{2318}{digit}").into()
    } else {
        format!("Ctrl {digit}").into()
    }
}

/// The shortcuts of the levels from the most urgent, then of clearing: ⌘ and a digit on macOS,
/// Ctrl and a digit on Linux and Windows. Spelled out per platform: `KeyBinding::new` cannot read
/// `secondary-`, which only a keymap loaded for a platform resolves.
fn digit_keystrokes(cx: &App) -> [&'static str; 5] {
    if cx.platform_info().is_mac() {
        ["cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-0"]
    } else {
        ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-0"]
    }
}
