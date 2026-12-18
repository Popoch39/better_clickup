//! The page the main area of the shell shows: the Spaces, with the board of the open List, the
//! Inbox, or the Preferences. The rail goes from one to the other; opening a List goes back to
//! the Spaces.

use gpui_kit::{App, Entity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Page {
    /// The board of the open List, or an invitation to pick one.
    #[default]
    Spaces,
    /// The Notifications of the Inbox.
    Inbox,
    Preferences,
}

/// Shows `to` in the main area. Nothing draws again when it shows already.
pub(super) fn go_to(page: &Entity<Page>, to: Page, cx: &mut App) {
    page.update(cx, |page, cx| {
        if *page != to {
            *page = to;
            cx.notify();
        }
    });
}
