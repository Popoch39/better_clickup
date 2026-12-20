//! The keys of the search of the open List as the Board view takes them: Ctrl+F and `/` put the
//! focus in the search of the view shown, Escape empties it, then leaves it.

use std::cell::Cell;
use std::rc::Rc;

use clickup::{BoardContent, StatusKind};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::test_support::{
    FRAMES_TO_SETTLE, advance, open_list, shown_search, start_app, switch_to,
};
use super::{BoardView, bind_board_keys};
use crate::features::board::fixtures::{status_of_kind, task};
use crate::features::board::state::show_loaded;
use crate::features::command_palette::{Toggle, bind_command_palette_keys};
use crate::preferences::{ListLayout, Preferences, TaskOpening};

/// The Task `id` at `status`, named `name`.
fn named(id: &str, status: &str, name: &str) -> clickup::Task {
    clickup::Task {
        name: name.to_owned(),
        ..task(id, status, 0.)
    }
}

/// Two Tasks to do, "a" holding "week" in its name and "b" not, and one done, "c".
fn content() -> BoardContent {
    BoardContent {
        statuses: vec![
            status_of_kind("to do", StatusKind::Open),
            status_of_kind("done", StatusKind::Done),
        ],
        tasks: vec![
            named("a", "to do", "Calendar week grid"),
            named("b", "to do", "Offline sync"),
            named("c", "done", "Release notes"),
        ],
    }
}

/// The Board view of a loaded List, its keys bound and the keyboard on it, as the user finds it
/// once they opened the List.
fn board_view(cx: &mut TestAppContext) -> (Entity<BoardView>, &mut VisualTestContext) {
    let session = start_app(cx);
    let (view, cx) = open_list("900", &session, cx);
    cx.update(|window, cx| {
        bind_board_keys(cx);
        let focus = view.read(cx).focus_handle.clone();
        window.focus(&focus, cx);
    });
    let board = view.read_with(cx, |view, _| view.board.clone());
    show_loaded(&board, content(), cx);
    advance(FRAMES_TO_SETTLE, cx);
    (view, cx)
}

/// Types `text` wherever the keyboard is.
fn type_text(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    advance(1, cx);
}

/// What the search field of the Board view shows.
fn board_search(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, cx| view.toolbar.read(cx).search_text(cx))
}

#[test]
fn ctrl_f_puts_the_focus_in_the_search_of_the_board_view() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    cx.simulate_keystrokes("ctrl-f");
    type_text("week", cx);

    assert_eq!(board_search(&view, cx), "week");
}

#[test]
fn ctrl_f_puts_the_focus_in_the_search_of_the_list_view() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);

    cx.simulate_keystrokes("ctrl-f");
    type_text("week", cx);

    assert_eq!(shown_search(&view, cx), "week");
}

#[test]
fn a_slash_puts_the_focus_in_the_search_when_no_field_has_it() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);

    cx.simulate_keystrokes("/");
    type_text("week", cx);

    assert_eq!(board_search(&view, cx), "week");
}

#[test]
fn a_slash_typed_in_a_field_is_typed_in_it() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    cx.simulate_keystrokes("ctrl-f");

    cx.simulate_keystrokes("a / b");
    advance(1, cx);

    assert_eq!(board_search(&view, cx), "a/b");
}

/// The ids of the Tasks each column shows, column by column, leaving cards left out.
fn cards(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    view.read_with(cx, |view, cx| {
        view.columns
            .read(cx)
            .columns()
            .iter()
            .map(|column| column.read(cx).kept_cards())
            .collect()
    })
}

/// Types `text` in the search of the Board view, reached by Ctrl+F.
fn search_for(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-f");
    type_text(text, cx);
}

#[test]
fn escape_in_a_search_holding_text_empties_it() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    cx.simulate_keystrokes("escape");
    advance(1, cx);

    assert_eq!(board_search(&view, cx), "");
    assert_eq!(cards(&view, cx), [vec!["a", "b"], vec!["c"]]);
}

#[test]
fn escape_in_a_search_holding_text_keeps_the_focus_in_it() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    cx.simulate_keystrokes("escape");
    type_text("sync", cx);

    assert_eq!(board_search(&view, cx), "sync");
}

/// Whether the sheet for a new Task is open.
fn new_task_sheet_open(view: &Entity<BoardView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.new_task_sheet.read(cx).is_open())
}

#[test]
fn escape_in_an_empty_search_takes_the_focus_out_so_that_n_opens_the_sheet_for_a_new_task() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    cx.simulate_keystrokes("ctrl-f");

    cx.simulate_keystrokes("escape n");

    assert!(new_task_sheet_open(&view, cx));
}

#[test]
fn a_second_escape_takes_the_focus_out_of_the_search_it_emptied() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    search_for("week", cx);

    cx.simulate_keystrokes("escape escape n");

    assert!(new_task_sheet_open(&view, cx));
}

#[test]
fn a_second_escape_takes_the_focus_out_of_the_search_of_the_list_view() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    switch_to(ListLayout::List, cx);
    advance(FRAMES_TO_SETTLE, cx);
    search_for("week", cx);

    cx.simulate_keystrokes("escape escape n");

    assert!(new_task_sheet_open(&view, cx));
}

/// Opens the Task "a" as a click on its card does, the keyboard on the view, in the sheet or the
/// drawer as `opening` says.
fn open_task_a(opening: TaskOpening, view: &Entity<BoardView>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        Preferences::global(cx).update(cx, |preferences, cx| {
            preferences.set_task_opening(opening, cx);
        });
        view.update(cx, |view, cx| view.open_task("a", None, window, cx));
    });
    advance(FRAMES_TO_SETTLE, cx);
}

#[test]
fn a_slash_leaves_the_search_behind_the_sheet_of_a_task_alone() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    open_task_a(TaskOpening::Sheet, &view, cx);

    cx.simulate_keystrokes("/");
    type_text("week", cx);

    assert_eq!(board_search(&view, cx), "");
}

#[test]
fn ctrl_f_leaves_the_search_behind_the_sheet_of_a_task_alone() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    open_task_a(TaskOpening::Sheet, &view, cx);

    cx.simulate_keystrokes("ctrl-f");
    type_text("week", cx);

    assert_eq!(board_search(&view, cx), "");
}

#[test]
fn ctrl_f_puts_the_focus_in_the_search_beside_the_drawer_of_a_task() {
    let mut cx = TestAppContext::single();
    let (view, cx) = board_view(&mut cx);
    open_task_a(TaskOpening::Drawer, &view, cx);

    cx.simulate_keystrokes("ctrl-f");
    type_text("week", cx);

    assert_eq!(board_search(&view, cx), "week");
}

#[test]
fn the_shortcut_of_the_command_palette_still_reaches_it_from_the_search() {
    let mut cx = TestAppContext::single();
    let (_, cx) = board_view(&mut cx);
    let toggles = Rc::new(Cell::new(0));
    let counted = toggles.clone();
    cx.update(|_, cx| {
        bind_command_palette_keys(cx);
        cx.on_action(move |_: &Toggle, _| counted.set(counted.get() + 1));
    });
    cx.simulate_keystrokes("ctrl-f");

    cx.simulate_keystrokes("ctrl-k");

    assert_eq!(toggles.get(), 1);
}
