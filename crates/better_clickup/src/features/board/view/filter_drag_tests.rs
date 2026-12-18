//! Dragging a card to another column of the Board view while the Filter of the List hides
//! Tasks: the drop changes the Status of its Task alone, a card the Filter no longer keeps where
//! it lands leaves, and a drop ClickUp refuses rolls back.

use std::net::TcpListener;

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point, px,
};

use super::BoardView;
use super::filter_tests::{board_view, cards, content, leaving, search_for};
use super::test_support::{FRAMES_TO_SETTLE, advance, click, open_list_at, start_app};
use crate::features::board::list_header::OVERDUE_SELECTOR;
use crate::features::board::state::{Board, Notice, show_loaded};

/// A ClickUp that takes every request and answers none: a move stays sent for the whole test.
/// Its requests wait as long as the listener is held.
fn unanswering_clickup() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
    let address = listener.local_addr().expect("the listener has an address");
    (listener, format!("http://{address}"))
}

/// The Board view of the List "900", loaded with [`content`], whose requests go to the ClickUp
/// at `clickup_url`.
fn board_view_at<'a>(
    clickup_url: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<BoardView>, &'a mut VisualTestContext) {
    let session = start_app(cx);
    let (view, cx) = open_list_at(clickup_url, "900", &session, cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    show_loaded(&board, content(), cx);
    advance(FRAMES_TO_SETTLE, cx);
    (view, cx)
}

/// Where `selector` lies in the window.
fn bounds_of(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("the window draws {selector}"))
}

/// Drags the card `card` by its top left corner, clear of the quick actions it shows under the
/// pointer, and drops it on the column `column`, as the user does with the mouse.
fn drag_card(card: &'static str, column: &'static str, cx: &mut VisualTestContext) {
    let from = bounds_of(card, cx).origin + point(px(20.), px(8.));
    let to = bounds_of(column, cx).center();
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    // Past the distance gpui waits for before a press becomes a drag.
    let lifted = from + point(px(10.), px(10.));
    cx.simulate_mouse_move(lifted, Some(MouseButton::Left), Modifiers::none());
    advance(1, cx);
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
    advance(1, cx);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    advance(1, cx);
}

/// The Task `task_id` as the board holds it.
fn task_of(view: &Entity<BoardView>, task_id: &str, cx: &mut VisualTestContext) -> clickup::Task {
    view.read_with(cx, |view, cx| view.board.read(cx).task(task_id).cloned())
        .unwrap_or_else(|| panic!("the board holds the Task {task_id}"))
}

#[test]
fn a_card_drops_into_a_column_the_filter_emptied() {
    let mut cx = TestAppContext::single();
    let (_clickup, url) = unanswering_clickup();
    let (view, cx) = board_view_at(&url, &mut cx);
    search_for("offline", cx);

    drag_card("board-card-b", "board-column-done", cx);

    assert_eq!(cards(&view, cx), [Vec::<&str>::new(), vec!["b"]]);
}

#[test]
fn a_card_dropped_under_the_filter_changes_the_status_of_its_task_alone() {
    let mut cx = TestAppContext::single();
    let (_clickup, url) = unanswering_clickup();
    let (view, cx) = board_view_at(&url, &mut cx);
    search_for("offline", cx);
    let before = task_of(&view, "b", cx);

    drag_card("board-card-b", "board-column-done", cx);

    let expected = clickup::Task {
        status: "done".to_owned(),
        ..before
    };
    assert_eq!(task_of(&view, "b", cx), expected);
}

#[test]
fn a_card_the_filter_no_longer_keeps_where_it_drops_leaves_as_it_fades_away() {
    let mut cx = TestAppContext::single();
    let (_clickup, url) = unanswering_clickup();
    let (view, cx) = board_view_at(&url, &mut cx);
    click(OVERDUE_SELECTOR, cx);
    advance(FRAMES_TO_SETTLE, cx);

    // Done, the Task is no longer overdue.
    drag_card("board-card-b", "board-column-done", cx);

    assert_eq!(leaving(&view, cx), [Vec::<&str>::new(), vec!["b"]]);
}

#[test]
fn a_card_the_filter_no_longer_keeps_where_it_drops_is_gone_once_it_has_faded_away() {
    let mut cx = TestAppContext::single();
    let (_clickup, url) = unanswering_clickup();
    let (view, cx) = board_view_at(&url, &mut cx);
    click(OVERDUE_SELECTOR, cx);
    drag_card("board-card-b", "board-column-done", cx);

    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(cards(&view, cx), [vec!["e"], Vec::<&str>::new()]);
    assert_eq!(leaving(&view, cx), [Vec::<&str>::new(), Vec::new()]);
}

/// Runs the window until ClickUp, which refuses every request in a test, has refused to move a
/// Task, and returns the name of that Task.
fn refused_move(board: &Entity<Board>, cx: &mut VisualTestContext) -> Option<String> {
    for _ in 0..500 {
        cx.run_until_parked();
        let refused = board.read_with(cx, |board, _| {
            match board.notice().map(|shown| &shown.notice) {
                Some(Notice::MoveRefused { task_name, .. }) => Some(task_name.clone()),
                _ => None,
            }
        });
        if refused.is_some() {
            return refused;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    None
}

#[test]
fn a_card_whose_drop_clickup_refuses_comes_back_to_its_column_under_the_filter() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    click(OVERDUE_SELECTOR, cx);
    drag_card("board-card-b", "board-column-done", cx);

    let refused = refused_move(&board, cx);
    advance(FRAMES_TO_SETTLE, cx);

    assert_eq!(refused.as_deref(), Some("Offline sync"));
    assert_eq!(cards(&view, cx), [vec!["b", "e"], Vec::<&str>::new()]);
}
