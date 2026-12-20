//! What the tests of the Board view share: an app started against a ClickUp that never answers,
//! the Board view of a List opened from it, and the frames, clicks and reads they go through.

use std::sync::Arc;
use std::time::Duration;

use clickup::{Client, List};
use gpui_kit::base::Root;
use gpui_kit::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

use super::BoardView;
use crate::preferences::{ListLayout, Preferences};
use crate::services::RuntimeBridge;
use crate::session::{SelectedList, Session};

/// How long a frame lasts on a screen at 60 Hz.
pub(super) const FRAME: Duration = Duration::from_millis(16);
/// Enough frames for whatever comes in to settle.
pub(super) const FRAMES_TO_SETTLE: usize = 30;
/// A ClickUp URL nothing answers at: the board stays loading until the test loads it.
const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";

/// Starts what the Board views of a test need, and the Session they open from, whose
/// requests reach a ClickUp that never answers.
pub(super) fn start_app(cx: &mut TestAppContext) -> Entity<Session> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        RuntimeBridge::new()
            .expect("the runtime starts")
            .install(cx);
        // Kept in no file, so that switching the layout leaves the user's own untouched.
        Preferences::global(cx);
    });
    cx.new(|_| Session::new(None, Some(SILENT_CLICKUP_URL.to_owned())))
}

/// The Board view of the List `list_id`, its board loading, opened from `session` in a window
/// of its own of a usual size, as the shell opens it each time the user chooses that List.
pub(super) fn open_list<'a>(
    list_id: &str,
    session: &Entity<Session>,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    open_list_at(SILENT_CLICKUP_URL, list_id, session, cx)
}

/// The Board view of [`open_list`], whose board sends its requests to the ClickUp at
/// `clickup_url`.
pub(super) fn open_list_at<'a>(
    clickup_url: &str,
    list_id: &str,
    session: &Entity<Session>,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let client =
        Client::with_personal_api_token("pk_test", Some(clickup_url)).expect("the client builds");
    let selected = SelectedList {
        list: List {
            id: list_id.to_owned(),
            name: format!("List {list_id}"),
            color: None,
        },
        space_name: "Product".to_owned(),
        folder_name: None,
    };
    let mut built = None;
    // Inside the root gpui-kit puts around every window, as `gpui_kit::open_window` does: it
    // holds the dialogs and menus the view opens.
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            BoardView::new(
                selected,
                Arc::new(client),
                crate::features::board::fixtures::user("183", "Maya Chen"),
                session,
                window,
                cx,
            )
        });
        built = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    (built.expect("the window built the view"), cx)
}

/// Switches the List to `layout`, as its entry in the dock does.
pub(super) fn switch_to(layout: ListLayout, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        Preferences::global(cx).update(cx, |preferences, cx| {
            preferences.set_list_layout(layout, cx);
        });
    });
}

/// Draws the next `frames` frames.
pub(super) fn advance(frames: usize, cx: &mut VisualTestContext) {
    for _ in 0..frames {
        cx.executor().advance_clock(FRAME);
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
    }
}

/// Clicks the middle of what `selector` names.
pub(super) fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("the window draws {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    advance(1, cx);
}

/// The ids of the Tasks the List view shows, in their order.
pub(super) fn shown_tasks(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.list_view
            .as_ref()
            .map(|list_view| list_view.read(cx).task_rows())
            .unwrap_or_default()
    })
}

/// What the search field of the List view shows.
pub(super) fn shown_search(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.list_view
            .as_ref()
            .map(|list_view| list_view.read(cx).search_text(cx))
            .unwrap_or_default()
    })
}
