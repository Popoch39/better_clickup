//! The Filter each List keeps while the Session lasts, as the user opens other Lists and comes
//! back, or switches layouts.

use std::time::{Duration, SystemTime};

use clickup::BoardContent;
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::BoardView;
use super::test_support::{
    FRAMES_TO_SETTLE, advance, click, open_list, shown_search, shown_tasks, start_app, switch_to,
};
use crate::features::board::fixtures::{status, task};
use crate::features::board::list_view::{OVERDUE_SELECTOR, SEARCH_SELECTOR};
use crate::features::board::state::show_loaded;
use crate::preferences::ListLayout;
use crate::session::Session;

/// Three Tasks to do: "a" holds "week" in its name, "b" is past its due date, "c" is
/// neither.
fn filtered_content() -> BoardContent {
    let named = |id: &str, name: &str| clickup::Task {
        name: name.to_owned(),
        ..task(id, "to do", 0.)
    };
    let late = clickup::Task {
        due_date: Some(SystemTime::now() - Duration::from_secs(3 * 24 * 60 * 60)),
        ..named("b", "Offline sync")
    };
    BoardContent {
        statuses: vec![status("to do"), status("done")],
        tasks: vec![
            named("a", "Calendar week grid"),
            late,
            named("c", "Release notes"),
        ],
    }
}

/// The List `list_id` opened from `session` in the List view of a window of its own, its
/// board loaded with [`filtered_content`].
fn open_in_list_view<'a>(
    list_id: &str,
    session: &Entity<Session>,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let (view, cx) = open_list(list_id, session, cx);
    switch_to(ListLayout::List, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    show_loaded(&board, filtered_content(), cx);
    advance(FRAMES_TO_SETTLE, cx);
    (view, cx)
}

/// Types `text` in the search of the List view, as the user does once they clicked it.
fn search_for(text: &str, cx: &mut VisualTestContext) {
    click(SEARCH_SELECTOR, cx);
    cx.simulate_input(text);
    advance(1, cx);
}

#[test]
fn a_search_is_still_there_after_opening_another_list_and_coming_back() {
    let mut cx = TestAppContext::single();
    let session = start_app(&mut cx);
    let (_, cx) = open_in_list_view("900", &session, &mut cx);
    search_for("week", cx);

    let (_, cx) = open_in_list_view("901", &session, cx);
    let (view, cx) = open_in_list_view("900", &session, cx);

    assert_eq!(shown_search(&view, cx), "week");
    assert_eq!(shown_tasks(&view, cx), ["a"]);
}

#[test]
fn overdue_is_still_on_after_opening_another_list_and_coming_back() {
    let mut cx = TestAppContext::single();
    let session = start_app(&mut cx);
    let (_, cx) = open_in_list_view("900", &session, &mut cx);
    click(OVERDUE_SELECTOR, cx);

    let (_, cx) = open_in_list_view("901", &session, cx);
    let (view, cx) = open_in_list_view("900", &session, cx);

    assert_eq!(shown_tasks(&view, cx), ["b"]);
}

#[test]
fn another_list_opens_unfiltered_whatever_the_filter_of_the_first() {
    let mut cx = TestAppContext::single();
    let session = start_app(&mut cx);
    let (_, cx) = open_in_list_view("900", &session, &mut cx);
    search_for("week", cx);
    click(OVERDUE_SELECTOR, cx);

    let (view, cx) = open_in_list_view("901", &session, cx);

    assert_eq!(shown_search(&view, cx), "");
    assert_eq!(shown_tasks(&view, cx), ["a", "b", "c"]);
}

#[test]
fn the_filter_is_kept_switching_to_the_board_view_and_back() {
    let mut cx = TestAppContext::single();
    let session = start_app(&mut cx);
    let (view, cx) = open_in_list_view("900", &session, &mut cx);
    search_for("week", cx);

    switch_to(ListLayout::Board, cx);
    advance(FRAMES_TO_SETTLE, cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(shown_tasks(&view, cx), ["a"]);
}

#[test]
fn the_search_ignores_case_accents_and_surrounding_spaces() {
    let mut cx = TestAppContext::single();
    let session = start_app(&mut cx);
    let (view, cx) = open_in_list_view("900", &session, &mut cx);

    search_for(" OFFLÏNE ", cx);

    assert_eq!(shown_tasks(&view, cx), ["b"]);
}
