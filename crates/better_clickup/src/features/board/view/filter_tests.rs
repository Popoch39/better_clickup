//! The Filter of the open List as the Board view shows it: its toolbar, the cards each column
//! keeps and how it counts them, and the List view showing the same Filter.

use std::time::{Duration, SystemTime};

use clickup::{BoardContent, StatusKind};
use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext};

use super::tests::{
    FRAMES_TO_SETTLE, advance, click, open_list, shown_search, shown_tasks, start_app, switch_to,
};
use super::{BoardView, CLEAR_FILTER_SELECTOR};
use crate::features::board::board_columns::COLUMNS_SELECTOR;
use crate::features::board::fixtures::{status_of_kind, task};
use crate::features::board::list_header::{OVERDUE_SELECTOR, SEARCH_SELECTOR};
use crate::features::board::list_summary::ListProgress;
use crate::features::board::list_view::{
    CLEAR_FILTER_SELECTOR as LIST_CLEAR_FILTER_SELECTOR, SEARCH_SELECTOR as LIST_SEARCH_SELECTOR,
};
use crate::features::board::state::{refresh_board, show_loaded};
use crate::features::board::updated_label::UPDATED_SELECTOR;
use crate::preferences::ListLayout;
use crate::session::Session;

/// The Task `id` at `status`, named `name`.
fn named(id: &str, status: &str, name: &str) -> clickup::Task {
    clickup::Task {
        name: name.to_owned(),
        ..task(id, status, 0.)
    }
}

/// `task`, three days past its due date.
fn late(task: clickup::Task) -> clickup::Task {
    clickup::Task {
        due_date: Some(SystemTime::now() - Duration::from_secs(3 * 24 * 60 * 60)),
        ..task
    }
}

/// Three Tasks to do: "a" holds "week" in its name, "b" is overdue, "e" is both; two done: "c"
/// holds "week", "d" does not.
pub(super) fn content() -> BoardContent {
    BoardContent {
        statuses: vec![
            status_of_kind("to do", StatusKind::Open),
            status_of_kind("done", StatusKind::Done),
        ],
        tasks: vec![
            named("a", "to do", "Calendar week grid"),
            late(named("b", "to do", "Offline sync")),
            late(named("e", "to do", "Week planning")),
            named("c", "done", "Week numbers"),
            named("d", "done", "Release notes"),
        ],
    }
}

/// The List `list_id` opened from `session` in the Board view of a window of its own, its board
/// loaded with [`content`].
fn open_in_board_view<'a>(
    list_id: &str,
    session: &Entity<Session>,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let (view, cx) = open_list(list_id, session, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    show_loaded(&board, content(), cx);
    advance(FRAMES_TO_SETTLE, cx);
    (view, cx)
}

/// The Board view of the List "900", loaded with [`content`].
pub(super) fn board_view(cx: &mut TestAppContext) -> (Entity<BoardView>, &mut VisualTestContext) {
    let session = start_app(cx);
    open_in_board_view("900", &session, cx)
}

/// Types `text` in the search of the Board view, as the user does once they clicked it.
pub(super) fn search_for(text: &str, cx: &mut VisualTestContext) {
    click(SEARCH_SELECTOR, cx);
    cx.simulate_input(text);
    advance(1, cx);
}

/// The ids of the Tasks each column shows, column by column, leaving cards left out.
pub(super) fn cards(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    view.read_with(cx, |view, cx| {
        view.columns
            .read(cx)
            .columns()
            .iter()
            .map(|column| column.read(cx).kept_cards())
            .collect()
    })
}

/// Where `selector` starts from the left of the window.
fn left_of(selector: &'static str, cx: &mut VisualTestContext) -> Pixels {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("the window draws {selector}"))
        .origin
        .x
}

#[test]
fn the_toolbar_shows_the_search_then_overdue_then_how_fresh_the_board_is() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    let lefts =
        [SEARCH_SELECTOR, OVERDUE_SELECTOR, UPDATED_SELECTOR].map(|selector| left_of(selector, cx));

    assert!(lefts[0] < lefts[1] && lefts[1] < lefts[2], "{lefts:?}");
}

#[test]
fn a_search_keeps_the_matching_cards_of_each_column() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("week", cx);

    assert_eq!(cards(&view, cx), [vec!["a", "e"], vec!["c"]]);
}

#[test]
fn a_column_the_search_empties_stays_shown() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("offline", cx);

    assert_eq!(cards(&view, cx), [vec!["b"], Vec::<&str>::new()]);
}

#[test]
fn overdue_keeps_the_overdue_cards_alone() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    click(OVERDUE_SELECTOR, cx);

    assert_eq!(cards(&view, cx), [vec!["b", "e"], Vec::<&str>::new()]);
}

#[test]
fn the_search_and_overdue_keep_the_cards_that_meet_both() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("week", cx);
    click(OVERDUE_SELECTOR, cx);

    assert_eq!(cards(&view, cx), [vec!["e"], Vec::<&str>::new()]);
}

#[test]
fn a_search_typed_in_the_board_view_shows_in_the_list_view() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(shown_search(&view, cx), "week");
    assert_eq!(shown_tasks(&view, cx), ["a", "e"]);
}

/// What the search field of the Board view shows.
fn board_search(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| {
        view.search.input().read(cx).value().to_string()
    })
}

#[test]
fn a_search_typed_in_the_list_view_shows_in_the_board_view() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    click(LIST_SEARCH_SELECTOR, cx);
    cx.simulate_input("week");
    advance(1, cx);

    switch_to(ListLayout::Board, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(board_search(&view, cx), "week");
    assert_eq!(cards(&view, cx), [vec!["a", "e"], vec!["c"]]);
}

/// How each column counts its Tasks, as its header shows it.
fn column_counts(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.columns
            .read(cx)
            .columns()
            .iter()
            .map(|column| column.read(cx).count_label())
            .collect()
    })
}

#[test]
fn a_column_counts_its_tasks_alone_while_the_filter_hides_none() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    assert_eq!(column_counts(&view, cx), ["3", "2"]);
}

#[test]
fn a_column_counts_the_kept_tasks_out_of_all_while_the_filter_hides_some() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("planning", cx);

    assert_eq!(column_counts(&view, cx), ["1/3", "0/2"]);
}

/// How each group of the List view counts its Tasks, as its header shows it.
fn group_counts(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.list_view
            .as_ref()
            .map(|list_view| list_view.read(cx).group_counts())
            .unwrap_or_default()
    })
}

#[test]
fn a_group_counts_the_kept_tasks_out_of_all_while_the_filter_hides_some() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(group_counts(&view, cx), ["2/3", "1/2"]);
}

#[test]
fn the_progress_of_the_list_counts_every_task_whatever_the_filter() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("planning", cx);

    let progress = view.read_with(cx, |view, _| {
        view.summary.as_ref().map(|summary| summary.progress)
    });
    assert_eq!(progress, Some(ListProgress { done: 2, total: 5 }));
}

/// The ids of the Tasks whose cards leave each column, column by column.
pub(super) fn leaving(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    view.read_with(cx, |view, cx| {
        view.columns
            .read(cx)
            .columns()
            .iter()
            .map(|column| column.read(cx).leaving_cards())
            .collect()
    })
}

#[test]
fn a_card_the_search_no_longer_keeps_leaves_its_column_as_it_fades_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("week", cx);

    assert_eq!(leaving(&view, cx), [vec!["b"], vec!["d"]]);
}

#[test]
fn a_card_the_search_no_longer_keeps_is_gone_once_it_has_faded_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(leaving(&view, cx), [Vec::<&str>::new(), Vec::new()]);
}

#[test]
fn a_card_erased_from_the_search_comes_back_at_once() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    cx.simulate_keystrokes("backspace backspace backspace backspace");
    advance(1, cx);

    assert_eq!(cards(&view, cx), [vec!["a", "b", "e"], vec!["c", "d"]]);
}

#[test]
fn a_task_renamed_out_of_the_search_leaves_its_column_as_it_fades_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());

    // Read at once: ClickUp, which nothing answers for in a test, would undo the rename.
    board.update(cx, |board, cx| board.rename_task("a", "Calendar grid", cx));

    assert_eq!(leaving(&view, cx), [vec!["a"], Vec::<&str>::new()]);
}

/// [`content`] once a Remote change renamed "c" to "Numbers".
fn c_renamed() -> BoardContent {
    let mut fresh = content();
    if let Some(c) = fresh.tasks.iter_mut().find(|task| task.id == "c") {
        c.name = "Numbers".to_owned();
    }
    fresh
}

#[test]
fn a_task_a_remote_change_takes_out_of_the_search_leaves_its_column_as_it_fades_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());

    refresh_board(&board, c_renamed(), cx);

    assert_eq!(leaving(&view, cx), [Vec::<&str>::new(), vec!["c"]]);
}

#[test]
fn a_task_a_remote_change_takes_out_of_the_search_is_gone_once_it_has_faded_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    refresh_board(&board, c_renamed(), cx);

    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(cards(&view, cx), [vec!["a", "e"], Vec::<&str>::new()]);
    assert_eq!(leaving(&view, cx), [Vec::<&str>::new(), Vec::new()]);
}

/// Whether the Board view says that the Filter keeps no Task, with its "Clear filter" button.
fn says_nothing_matches(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(CLEAR_FILTER_SELECTOR).is_some()
}

#[test]
fn a_search_matching_nothing_says_so_over_the_columns() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    search_for("zzz", cx);
    advance(FRAMES_TO_SETTLE, cx);

    let columns = cx
        .debug_bounds(COLUMNS_SELECTOR)
        .expect("the columns stay shown");
    let button = cx
        .debug_bounds(CLEAR_FILTER_SELECTOR)
        .expect("the Board view says nothing matches");
    assert!(
        columns.contains(&button.center()),
        "{button:?} over {columns:?}"
    );
}

#[test]
fn a_search_matching_some_tasks_says_nothing_of_the_kind() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert!(!says_nothing_matches(cx));
}

#[test]
fn clear_filter_empties_the_search_and_switches_overdue_off() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(OVERDUE_SELECTOR, cx);
    search_for("release", cx);
    advance(FRAMES_TO_SETTLE, cx);

    click(CLEAR_FILTER_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(board_search(&view, cx), "");
    assert_eq!(cards(&view, cx), [vec!["a", "b", "e"], vec!["c", "d"]]);
}

#[test]
fn the_message_leaves_once_the_filter_keeps_a_task_again() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);
    search_for("weekz", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let said = says_nothing_matches(cx);

    cx.simulate_keystrokes("backspace");
    advance(FRAMES_TO_SETTLE, cx);

    assert!(said);
    assert!(!says_nothing_matches(cx));
}

/// The Board view of [`board_view`] switched to the List view, its search holding `text`.
fn list_view_searching<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let (view, cx) = board_view(cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    click(LIST_SEARCH_SELECTOR, cx);
    cx.simulate_input(text);
    advance(FRAMES_TO_SETTLE, cx);
    (view, cx)
}

#[test]
fn a_search_matching_nothing_says_so_in_place_of_the_rows() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_searching("zzz", &mut cx);

    assert!(shown_tasks(&view, cx).is_empty());
    assert!(cx.debug_bounds(LIST_CLEAR_FILTER_SELECTOR).is_some());
}

#[test]
fn clear_filter_in_the_list_view_shows_every_task_again() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_searching("zzz", &mut cx);

    click(LIST_CLEAR_FILTER_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    // The Tasks done start in a closed group.
    assert_eq!(shown_tasks(&view, cx), ["a", "b", "e"]);
    assert_eq!(shown_search(&view, cx), "");
    assert!(cx.debug_bounds(LIST_CLEAR_FILTER_SELECTOR).is_none());
}
