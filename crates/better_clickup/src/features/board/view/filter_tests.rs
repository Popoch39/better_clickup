//! The Filter of the open List as the Board view shows it: its toolbar, the cards each column
//! keeps and how it counts them, and the List view showing the same Filter.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use clickup::{BoardContent, Priority, StatusKind, Tag};
use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext};

use super::test_support::{
    FRAME, FRAMES_TO_SETTLE, advance, click, open_list, shown_search, shown_tasks, start_app,
    switch_to,
};
use super::{BoardView, CLEAR_FILTER_SELECTOR};
use crate::features::board::board_columns::COLUMNS_SELECTOR;
use crate::features::board::filter_menu::bind_filter_menu_keys;
use crate::features::board::fixtures::{status_of_kind, task, user, with_subtasks};
use crate::features::board::list_header::{
    ASSIGNED_KNOB_SELECTOR, ASSIGNED_SELECTOR, FILTER_SELECTOR, OVERDUE_SELECTOR, SEARCH_SELECTOR,
};
use crate::features::board::list_summary::ListProgress;
use crate::features::board::list_view::{
    ASSIGNED_KNOB_SELECTOR as LIST_ASSIGNED_KNOB_SELECTOR,
    ASSIGNED_SELECTOR as LIST_ASSIGNED_SELECTOR,
    CLEAR_FILTER_SELECTOR as LIST_CLEAR_FILTER_SELECTOR, FILTER_SELECTOR as LIST_FILTER_SELECTOR,
    SEARCH_SELECTOR as LIST_SEARCH_SELECTOR,
};
use crate::features::board::state::{BoardState, Step, TaskPlace, refresh_board, show_loaded};
use crate::features::board::task_create::blank_task;
use crate::features::board::updated_label::UPDATED_SELECTOR;
use crate::preferences::ListLayout;
use crate::session::{Filter, Session, change_filter};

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

/// `task` assigned to the Authorized User of the tests.
fn mine(task: clickup::Task) -> clickup::Task {
    clickup::Task {
        assignees: vec![user("183", "Maya Chen")],
        ..task
    }
}

/// `task` assigned to someone else than the Authorized User.
fn theirs(task: clickup::Task) -> clickup::Task {
    clickup::Task {
        assignees: vec![user("7", "Theo Martin")],
        ..task
    }
}

/// `task`, one Subtask of which, and not itself, is assigned to the Authorized User.
fn subtask_mine(task: clickup::Task) -> clickup::Task {
    let mut task = with_subtasks(task, &[("s", status_of_kind("to do", StatusKind::Open))]);
    task.subtask_list[0].task = mine(task.subtask_list[0].task.clone());
    task
}

/// Three Tasks to do: "a" holds "week" in its name, "b" is overdue, "e" is both; two done: "c"
/// holds "week", "d" does not. The Authorized User is assigned to "a", "b" and "c"; someone
/// else to "e"; only a Subtask of "d" is the Authorized User's.
pub(super) fn content() -> BoardContent {
    BoardContent {
        statuses: vec![
            status_of_kind("to do", StatusKind::Open),
            status_of_kind("done", StatusKind::Done),
        ],
        tasks: vec![
            mine(named("a", "to do", "Calendar week grid")),
            mine(late(named("b", "to do", "Offline sync"))),
            theirs(late(named("e", "to do", "Week planning"))),
            mine(named("c", "done", "Week numbers")),
            subtask_mine(named("d", "done", "Release notes")),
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
fn the_toolbar_shows_the_search_then_the_filter_menu_then_assigned_to_me_then_overdue_then_how_fresh_the_board_is()
 {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    let lefts = [
        SEARCH_SELECTOR,
        FILTER_SELECTOR,
        ASSIGNED_SELECTOR,
        OVERDUE_SELECTOR,
        UPDATED_SELECTOR,
    ]
    .map(|selector| left_of(selector, cx));

    assert!(lefts.is_sorted() && lefts[0] != lefts[1], "{lefts:?}");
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
    view.read_with(cx, |view, cx| view.toolbar.read(cx).search_text(cx))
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

/// How high the card of the Task "b" stands in its column, its gap under it included.
fn height_of_card_b(cx: &mut VisualTestContext) -> Pixels {
    cx.debug_bounds("board-card-b")
        .expect("the column draws the card of b")
        .size
        .height
}

#[test]
fn a_card_kept_again_halfway_out_opens_its_place_again_from_where_it_was() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);
    let whole = height_of_card_b(cx);
    search_for("week", cx);
    advance(4, cx);
    let halfway = height_of_card_b(cx);

    cx.simulate_keystrokes("backspace backspace backspace backspace");
    advance(1, cx);

    let turned = height_of_card_b(cx);
    assert!(halfway < whole, "{halfway:?} of {whole:?}");
    assert!(
        turned > halfway && turned < whole,
        "{turned:?} after {halfway:?} of {whole:?}"
    );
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

/// The Board view of [`board_view`] switched to the List view, its search holding `text` from
/// the frame before.
fn list_view_just_searching<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let (view, cx) = board_view(cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    click(LIST_SEARCH_SELECTOR, cx);
    cx.simulate_input(text);
    advance(1, cx);
    (view, cx)
}

/// The ids of the Tasks whose rows leave the List view, in their order.
fn leaving_rows(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.list_view
            .as_ref()
            .map(|list_view| list_view.read(cx).leaving_rows())
            .unwrap_or_default()
    })
}

#[test]
fn a_row_the_search_no_longer_keeps_leaves_the_list_view_as_it_fades_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_just_searching("week", &mut cx);

    assert_eq!(shown_tasks(&view, cx), ["a", "e"]);
    assert_eq!(leaving_rows(&view, cx), ["b"]);
}

#[test]
fn a_row_the_search_no_longer_keeps_is_gone_once_it_has_faded_away() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_just_searching("week", &mut cx);

    advance(FRAMES_TO_SETTLE, cx);

    assert!(leaving_rows(&view, cx).is_empty());
}

#[test]
fn a_row_erased_from_the_search_while_it_leaves_comes_back_at_once() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_just_searching("week", &mut cx);

    cx.simulate_keystrokes("backspace backspace backspace backspace");
    advance(1, cx);

    assert_eq!(shown_tasks(&view, cx), ["a", "b", "e"]);
    assert!(leaving_rows(&view, cx).is_empty());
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

#[test]
fn assigned_to_me_keeps_the_cards_of_the_authorized_user_alone() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    click(ASSIGNED_SELECTOR, cx);

    assert_eq!(cards(&view, cx), [vec!["a", "b"], vec!["c"]]);
}

#[test]
fn assigned_to_me_and_the_search_keep_the_cards_that_meet_both() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("week", cx);
    click(ASSIGNED_SELECTOR, cx);

    assert_eq!(cards(&view, cx), [vec!["a"], vec!["c"]]);
}

#[test]
fn assigned_to_me_and_overdue_keep_the_cards_that_meet_both() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    click(ASSIGNED_SELECTOR, cx);
    click(OVERDUE_SELECTOR, cx);

    assert_eq!(cards(&view, cx), [vec!["b"], Vec::<&str>::new()]);
}

#[test]
fn assigned_to_me_switched_off_again_brings_every_card_back() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);

    click(ASSIGNED_SELECTOR, cx);

    assert_eq!(cards(&view, cx), [vec!["a", "b", "e"], vec!["c", "d"]]);
}

/// The Board view of [`content`], "a" urgent and tagged "bug", "e" of a low priority and tagged
/// "bug" too, its Filter menu open.
fn filter_menu_open(cx: &mut TestAppContext) -> (Entity<BoardView>, &mut VisualTestContext) {
    let (view, cx) = board_view(cx);
    cx.update(|_, cx| bind_filter_menu_keys(cx));
    let mut content = content();
    for task in &mut content.tasks {
        task.priority = match task.id.as_str() {
            "a" => Some(Priority::Urgent),
            "e" => Some(Priority::Low),
            _ => continue,
        };
        task.tags = vec![Tag {
            name: "bug".to_owned(),
            foreground: None,
            background: None,
        }];
    }
    let board = view.read_with(cx, |view, _| view.board.clone());
    show_loaded(&board, content, cx);
    advance(FRAMES_TO_SETTLE, cx);
    click(FILTER_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);
    (view, cx)
}

#[test]
fn a_priority_picked_in_the_filter_menu_keeps_its_cards_alone() {
    let mut cx = TestAppContext::single();
    let (view, cx) = filter_menu_open(&mut cx);

    click("filter-priority-Urgent", cx);

    assert_eq!(cards(&view, cx), [vec!["a"], Vec::<&str>::new()]);
}

#[test]
fn criteria_picked_one_after_the_other_in_the_open_menu_keep_the_cards_that_meet_them() {
    let mut cx = TestAppContext::single();
    let (view, cx) = filter_menu_open(&mut cx);

    click("filter-priority-Urgent", cx);
    click("filter-priority-Low", cx);
    assert_eq!(cards(&view, cx), [vec!["a", "e"], Vec::<&str>::new()]);

    click("filter-assignee-7", cx);
    assert_eq!(cards(&view, cx), [vec!["e"], Vec::<&str>::new()]);
}

#[test]
fn enter_picks_the_criterion_the_query_of_the_filter_menu_finds_and_takes_it_off() {
    let mut cx = TestAppContext::single();
    let (view, cx) = filter_menu_open(&mut cx);

    cx.simulate_input("bug");
    cx.simulate_keystrokes("enter");
    advance(1, cx);
    assert_eq!(cards(&view, cx)[0], ["a", "e"]);

    cx.simulate_keystrokes("enter");
    advance(1, cx);
    assert_eq!(cards(&view, cx)[0], ["a", "e", "b"]);
}

#[test]
fn a_click_in_the_filter_menu_leaves_the_typing_to_its_search() {
    let mut cx = TestAppContext::single();
    let (_, cx) = filter_menu_open(&mut cx);
    click("filter-priority-Urgent", cx);

    cx.simulate_input("bug");
    advance(1, cx);

    assert!(cx.debug_bounds("filter-tag-bug").is_some());
    assert!(cx.debug_bounds("filter-priority-Urgent").is_none());
}

#[test]
fn escape_closes_the_filter_menu_and_keeps_what_it_picked() {
    let mut cx = TestAppContext::single();
    let (view, cx) = filter_menu_open(&mut cx);
    click("filter-priority-Urgent", cx);

    cx.simulate_keystrokes("escape");
    advance(FRAMES_TO_SETTLE, cx);

    assert!(cx.debug_bounds("filter-priority-Urgent").is_none());
    assert_eq!(cards(&view, cx)[0], ["a"]);
}

#[test]
fn a_criterion_picked_in_the_list_view_filters_the_board_view_too() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    click(LIST_FILTER_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    click("filter-assignee-7", cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(shown_tasks(&view, cx), ["e"]);
    assert_eq!(cards(&view, cx), [vec!["e"], Vec::<&str>::new()]);
}

/// How many Tasks the Overdue toggle of the Board view counts.
fn overdue_count(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, cx| view.toolbar.read(cx).overdue_count())
}

#[test]
fn the_overdue_toggle_counts_every_late_task_while_no_criterion_is_on() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    assert_eq!(overdue_count(&view, cx), 2);
}

#[test]
fn the_overdue_toggle_counts_the_late_tasks_of_the_authorized_user_under_assigned_to_me() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    click(ASSIGNED_SELECTOR, cx);

    assert_eq!(overdue_count(&view, cx), 1);
}

#[test]
fn the_overdue_toggle_counts_the_late_tasks_the_search_keeps() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    search_for("planning", cx);

    assert_eq!(overdue_count(&view, cx), 1);
}

/// How many Tasks the Overdue toggle of the List view counts.
fn list_overdue_count(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, cx| {
        view.list_view
            .as_ref()
            .map_or(0, |list_view| list_view.read(cx).overdue_count(cx))
    })
}

#[test]
fn assigned_to_me_switched_on_in_the_board_view_filters_the_list_view_too() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);

    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);

    // The group of the done Tasks, where "c" is, starts closed.
    assert_eq!(shown_tasks(&view, cx), ["a", "b"]);
    assert_eq!(list_overdue_count(&view, cx), 1);
}

/// How far the knob of the Assigned to me switch sits from the left of the switch, past the
/// 10 px of padding before its track: 2 px while off, 14 px once on.
fn knob_offset(switch: &'static str, knob: &'static str, cx: &mut VisualTestContext) -> f32 {
    f32::from(left_of(knob, cx) - left_of(switch, cx)) - 10.
}

/// [`knob_offset`] of the Board view.
fn board_knob_offset(cx: &mut VisualTestContext) -> f32 {
    knob_offset(ASSIGNED_SELECTOR, ASSIGNED_KNOB_SELECTOR, cx)
}

#[test]
fn the_switch_shows_on_in_the_list_view_once_switched_on_in_the_board_view() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);

    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(
        knob_offset(LIST_ASSIGNED_SELECTOR, LIST_ASSIGNED_KNOB_SELECTOR, cx),
        14.
    );
}

#[test]
fn assigned_to_me_switched_on_in_the_list_view_filters_the_board_view_too() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    click(LIST_ASSIGNED_SELECTOR, cx);

    switch_to(ListLayout::Board, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(cards(&view, cx), [vec!["a", "b"], vec!["c"]]);
    assert_eq!(board_knob_offset(cx), 14.);
}

#[test]
fn the_knob_rests_at_the_start_of_the_track_while_assigned_to_me_is_off() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    assert_eq!(board_knob_offset(cx), 2.);
}

#[test]
fn the_knob_slides_along_the_track_as_assigned_to_me_switches_on() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    click(ASSIGNED_SELECTOR, cx);
    advance(1, cx);

    let offset = board_knob_offset(cx);
    assert!(offset > 2. && offset < 14., "{offset}");
}

#[test]
fn the_knob_ends_at_the_end_of_the_track_once_assigned_to_me_is_on() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);

    click(ASSIGNED_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(board_knob_offset(cx), 14.);
}

/// Plays the next `frames` frames as the platform does: each delivers what the last one asked
/// for, then draws the window again, reusing what the cached views drew.
fn play(frames: usize, cx: &mut VisualTestContext) {
    for _ in 0..frames {
        cx.executor().advance_clock(FRAME);
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    }
}

/// Counts each time the Board view is told to draw again, from now on and for as long as the
/// subscription is held. The frame asked for until now is delivered first, as the platform would
/// have: [`advance`] draws again without delivering it.
fn count_draws(
    view: &Entity<BoardView>,
    cx: &mut VisualTestContext,
) -> (Rc<Cell<usize>>, gpui_kit::Subscription) {
    play(1, cx);
    let notified = Rc::new(Cell::new(0));
    let counter = notified.clone();
    let observing = cx.update(|_, cx| cx.observe(view, move |_, _| counter.set(counter.get() + 1)));
    (notified, observing)
}

#[test]
fn nothing_draws_the_board_view_again_once_the_switch_has_settled() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);
    let (drawn, _observing) = count_draws(&view, cx);

    play(FRAMES_TO_SETTLE, cx);

    assert_eq!(drawn.get(), 0);
}

#[test]
fn the_switch_sliding_draws_the_toolbar_again_and_not_the_board_view() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);
    let (drawn, _observing) = count_draws(&view, cx);

    play(FRAMES_TO_SETTLE, cx);

    assert_eq!(drawn.get(), 0);
}

#[test]
fn the_message_rising_in_draws_the_board_view_no_more() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("zzz", cx);
    let (drawn, _observing) = count_draws(&view, cx);

    play(FRAMES_TO_SETTLE, cx);

    assert_eq!(drawn.get(), 0);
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
#[test]
fn clear_filter_switches_assigned_to_me_off() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);
    search_for("zzz", cx);
    advance(FRAMES_TO_SETTLE, cx);

    click(CLEAR_FILTER_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(cards(&view, cx), [vec!["a", "b", "e"], vec!["c", "d"]]);
    assert_eq!(board_knob_offset(cx), 2.);
}

/// Creates a Task named `name` at "to do", as the field of its column, the sheet and the N key
/// do, and returns the id it shows under while ClickUp creates it. Read before ClickUp, which
/// nothing answers for in a test, refuses it.
fn create(name: &str, view: &Entity<BoardView>, cx: &mut VisualTestContext) -> String {
    let board = view.read_with(cx, |view, _| view.board.clone());
    board.update(cx, |board, cx| {
        assert!(board.create_task(blank_task(name, "to do"), cx));
    });
    last_task(view, cx).map(|task| task.id).unwrap_or_default()
}

/// The Task the board holds last: the one created last.
fn last_task(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Option<clickup::Task> {
    view.read_with(cx, |view, cx| match view.board.read(cx).state() {
        BoardState::Loaded(content) => content.tasks.last().cloned(),
        BoardState::Loading | BoardState::Failed(_) => None,
    })
}

#[test]
fn a_task_created_under_a_search_its_name_does_not_hold_stays_shown() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);

    let created = create("Offline notes", &view, cx);

    assert_eq!(cards(&view, cx)[0], ["a", "e", created.as_str()]);
}

#[test]
fn a_task_created_under_a_search_stays_shown_once_clickup_created_it() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let created = create("Offline notes", &view, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());

    board.update(cx, |board, cx| {
        board.answer_creation(&created, named("x", "to do", "Offline notes"), cx);
    });
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(cards(&view, cx)[0], ["a", "e", "x"]);
}

#[test]
fn a_task_created_under_a_search_leaves_once_the_filter_changes() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let created = create("Offline notes", &view, cx);
    let filter = view.read_with(cx, |view, cx| view.board.read(cx).filter().clone());

    // Read at once: ClickUp, which nothing answers for in a test, would take the Task away.
    cx.update(|_, cx| change_filter(&filter, cx, Filter::toggle_overdue));

    assert_eq!(leaving(&view, cx)[0], ["a", created.as_str()]);
}

#[test]
fn a_task_created_under_assigned_to_me_is_assigned_to_the_authorized_user() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    create("Offline notes", &view, cx);

    let assignees: Vec<String> = last_task(&view, cx)
        .map(|task| task.assignees.into_iter().map(|user| user.id).collect())
        .unwrap_or_default();
    assert_eq!(assignees, ["183"]);
}

#[test]
fn a_task_created_under_assigned_to_me_stays_shown() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    click(ASSIGNED_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    let created = create("Offline notes", &view, cx);

    assert_eq!(cards(&view, cx)[0], ["a", "b", created.as_str()]);
}

#[test]
fn a_task_created_without_assigned_to_me_is_assigned_to_nobody() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    create("Offline notes", &view, cx);

    let assigned = last_task(&view, cx).is_some_and(|task| !task.assignees.is_empty());
    assert!(!assigned);
}

/// The Task open in the drawer or the sheet.
fn open_task(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| {
        view.board.read(cx).selected_task_id().map(str::to_owned)
    })
}

/// The Board view of [`board_view`] under Assigned to me, the Task "a" open, once the
/// Authorized User unassigned themselves from it.
fn a_unassigned_under_assigned_to_me(
    cx: &mut TestAppContext,
) -> (Entity<BoardView>, &mut VisualTestContext) {
    let (view, cx) = board_view(cx);
    click(ASSIGNED_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    board.update(cx, |board, cx| board.select_task("a", cx));
    advance(FRAMES_TO_SETTLE, cx);

    // Read at once: ClickUp, which nothing answers for in a test, would undo the change.
    board.update(cx, |board, cx| {
        board.toggle_assignee("a", &user("183", "Maya Chen"), cx);
    });
    (view, cx)
}

#[test]
fn the_open_task_stays_open_once_the_authorized_user_unassigns_themselves() {
    let mut cx = TestAppContext::single();
    let (view, cx) = a_unassigned_under_assigned_to_me(&mut cx);

    assert_eq!(open_task(&view, cx).as_deref(), Some("a"));
}

#[test]
fn the_card_of_the_open_task_leaves_once_the_authorized_user_unassigns_themselves() {
    let mut cx = TestAppContext::single();
    let (view, cx) = a_unassigned_under_assigned_to_me(&mut cx);

    assert_eq!(leaving(&view, cx)[0], ["a"]);
}

/// The Board view of [`board_view`] searching "week", which keeps "a" and "e" to do and "c"
/// done, with the Task `task_id` open.
fn open_under_week<'a>(
    task_id: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let (view, cx) = board_view(cx);
    search_for("week", cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    board.update(cx, |board, cx| board.select_task(task_id, cx));
    advance(1, cx);
    (view, cx)
}

/// Steps from the open Task one `step`, as the arrows of the sheet do, and returns the Task
/// open then.
fn step(step: Step, view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Option<String> {
    let board = view.read_with(cx, |view, _| view.board.clone());
    board.update(cx, |board, cx| board.step_selected_task(step, cx));
    advance(1, cx);
    open_task(view, cx)
}

#[test]
fn the_next_task_skips_the_tasks_the_filter_hides() {
    let mut cx = TestAppContext::single();
    let (view, cx) = open_under_week("a", &mut cx);

    assert_eq!(step(Step::Next, &view, cx).as_deref(), Some("e"));
}

#[test]
fn the_previous_task_before_the_first_kept_is_the_last_kept() {
    let mut cx = TestAppContext::single();
    let (view, cx) = open_under_week("a", &mut cx);

    assert_eq!(step(Step::Previous, &view, cx).as_deref(), Some("c"));
}

#[test]
fn the_next_task_from_an_open_task_the_filter_hides_is_the_next_kept() {
    let mut cx = TestAppContext::single();
    let (view, cx) = open_under_week("b", &mut cx);

    assert_eq!(step(Step::Next, &view, cx).as_deref(), Some("e"));
}

/// Where the open Task stands among the Tasks the Filter keeps, as the sheet says it.
fn place(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Option<TaskPlace> {
    view.read_with(cx, |view, cx| view.board.read(cx).selected_task_place(cx))
}

#[test]
fn the_open_task_is_counted_among_the_tasks_the_filter_keeps() {
    let mut cx = TestAppContext::single();
    let (view, cx) = open_under_week("e", &mut cx);

    let expected = TaskPlace {
        number: Some(2),
        count: 3,
    };
    assert_eq!(place(&view, cx), Some(expected));
}

#[test]
fn an_open_task_the_filter_hides_has_no_number_among_those_it_keeps() {
    let mut cx = TestAppContext::single();
    let (view, cx) = open_under_week("b", &mut cx);

    let expected = TaskPlace {
        number: None,
        count: 3,
    };
    assert_eq!(place(&view, cx), Some(expected));
}

/// The Board view of [`board_view`] in the List view, the Tasks "a" and "b" checked.
fn list_view_with_a_and_b_checked(
    cx: &mut TestAppContext,
) -> (Entity<BoardView>, &mut VisualTestContext) {
    let (view, cx) = board_view(cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    board.update(cx, |board, cx| {
        board.toggle_checked("a", cx);
        board.toggle_checked("b", cx);
    });
    advance(1, cx);
    (view, cx)
}

/// The Tasks checked for the bulk bar, which counts them.
fn checked(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| view.board.read(cx).checked_tasks().to_vec())
}

#[test]
fn a_search_unchecks_the_checked_tasks_it_hides() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_with_a_and_b_checked(&mut cx);

    click(LIST_SEARCH_SELECTOR, cx);
    cx.simulate_input("week");
    advance(1, cx);

    assert_eq!(checked(&view, cx), ["a"]);
}

#[test]
fn assigned_to_me_unchecks_the_checked_tasks_it_hides() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    board.update(cx, |board, cx| {
        board.toggle_checked("a", cx);
        board.toggle_checked("e", cx);
    });
    advance(1, cx);

    click(LIST_ASSIGNED_SELECTOR, cx);

    assert_eq!(checked(&view, cx), ["a"]);
}

#[test]
fn a_change_of_the_filter_that_hides_no_checked_task_keeps_them_checked() {
    let mut cx = TestAppContext::single();
    let (view, cx) = list_view_with_a_and_b_checked(&mut cx);

    click(LIST_ASSIGNED_SELECTOR, cx);

    assert_eq!(checked(&view, cx), ["a", "b"]);
}
