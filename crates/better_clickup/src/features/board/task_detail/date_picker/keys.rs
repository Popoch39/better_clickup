//! The keys that drive the date picker while it is open: the arrows move through the days, Enter
//! picks one, Tab goes from the start to the due date and back.

use gpui_kit::{App, KeyBinding};

/// The key context of the panel of the date picker.
pub(super) const KEY_CONTEXT: &str = "DatePicker";

gpui_kit::actions!(
    date_picker,
    [
        /// Moves the day under the keyboard one day back.
        PreviousDay,
        /// Moves the day under the keyboard one day on.
        NextDay,
        /// Moves the day under the keyboard one week back.
        PreviousWeek,
        /// Moves the day under the keyboard one week on.
        NextWeek,
        /// Shows the month before.
        PreviousMonth,
        /// Shows the month after.
        NextMonth,
        /// Brings the day under the keyboard back to today.
        GoToToday,
        /// Picks the day under the keyboard.
        PickDay,
        /// Goes from the start to the due date, or back.
        SwitchSlot,
        /// Clears the date being set.
        ClearSlot,
    ]
);

/// Binds the keys of the date picker. Called once, at startup.
pub fn bind_date_picker_keys(cx: &mut App) {
    // The panel sits deeper than the popover around it, which leaves Enter and Space to the
    // controls inside: these bindings take them.
    cx.bind_keys([
        KeyBinding::new("left", PreviousDay, Some(KEY_CONTEXT)),
        KeyBinding::new("right", NextDay, Some(KEY_CONTEXT)),
        KeyBinding::new("up", PreviousWeek, Some(KEY_CONTEXT)),
        KeyBinding::new("down", NextWeek, Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", PreviousMonth, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", NextMonth, Some(KEY_CONTEXT)),
        KeyBinding::new("t", GoToToday, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", PickDay, Some(KEY_CONTEXT)),
        KeyBinding::new("space", PickDay, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", SwitchSlot, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", SwitchSlot, Some(KEY_CONTEXT)),
        KeyBinding::new("backspace", ClearSlot, Some(KEY_CONTEXT)),
        KeyBinding::new("delete", ClearSlot, Some(KEY_CONTEXT)),
    ]);
}
