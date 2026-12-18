//! What a frame of the open List costs: how long the window takes to answer the changes a user
//! causes most, in the Board view and in the List view, from the event to the end of the draw.
//! Drawn in a headless window, so the cost is that of the CPU side of a frame, and the text system
//! of a test shapes no glyph.
//!
//! `cargo test -p better_clickup frame_cost -- --ignored --nocapture`

use std::time::{Duration, Instant, SystemTime};

use clickup::{BoardContent, Priority, Status, StatusKind, SubtaskProgress, Tag};
use gpui_kit::{
    Entity, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px,
};

use super::test_support::{open_list, start_app, switch_to};
use super::{BoardView, FocusSearch, bind_board_keys};
use crate::features::board::draw_count::take_draws;
use crate::features::board::fixtures::{task, user};
use crate::features::board::state::{Board, BoardState, show_loaded};
use crate::preferences::ListLayout;

const STATUSES: usize = 6;
const TASKS_PER_STATUS: usize = 40;
/// The time between two frames of a 120 Hz screen.
const FRAME: Duration = Duration::from_micros(8_333);
/// How many frames of a change are drawn at most: longer than the slowest transition of the
/// design.
const FRAMES: usize = 60;

fn content() -> BoardContent {
    let statuses: Vec<Status> = (0..STATUSES)
        .map(|index| Status {
            name: format!("status {index}"),
            color: Some("#7b68ee".to_owned()),
            kind: StatusKind::Custom,
        })
        .collect();
    let mut tasks = Vec::new();
    for (column, status) in statuses.iter().enumerate() {
        for row in 0..TASKS_PER_STATUS {
            let id = format!("{column}-{row}");
            let mut task = task(&id, &status.name, tasks.len() as f64);
            task.name = format!("Ship the thing number {row} of the column {column}, with care");
            task.custom_id = Some(format!("BC-{column}{row}"));
            task.priority = Some(Priority::High);
            task.assignees = vec![user("1", "Ada Lovelace"), user("2", "Alan Turing")];
            task.subtasks = SubtaskProgress { total: 5, done: 2 };
            task.due_date = Some(SystemTime::now() + Duration::from_secs(86_400 * row as u64));
            task.tags = vec![
                Tag {
                    name: "frontend".to_owned(),
                    foreground: Some("#ffffff".to_owned()),
                    background: Some("#7b68ee".to_owned()),
                },
                Tag {
                    name: "urgent".to_owned(),
                    foreground: None,
                    background: None,
                },
            ];
            task.description = Some("A description of a few words, as most Tasks have.".repeat(4));
            tasks.push(task);
        }
    }
    BoardContent { statuses, tasks }
}

/// What the frames of one change cost, and how many rows and cards they drew in all.
#[derive(Default)]
struct Costs {
    frames: Vec<Duration>,
    /// How many rows and cards each frame drew.
    draws: Vec<usize>,
}

impl Costs {
    /// Runs `change`, which the window answers with a frame, and counts that frame.
    fn change(&mut self, cx: &mut VisualTestContext, change: impl FnOnce(&mut VisualTestContext)) {
        let start = Instant::now();
        change(cx);
        cx.run_until_parked();
        self.count(start);
    }

    /// Counts the frame started at `start`, with the rows and the cards it drew.
    fn count(&mut self, start: Instant) {
        self.frames.push(start.elapsed());
        self.draws.push(take_draws());
    }

    /// Draws the frames that follow a change, one screen frame apart, until nothing asks for
    /// another, and counts each.
    fn settle(&mut self, cx: &mut VisualTestContext) -> usize {
        for frame in 0..FRAMES {
            cx.executor().advance_clock(FRAME);
            let start = Instant::now();
            let asked = cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            if asked == 0 {
                return frame;
            }
            self.count(start);
        }
        FRAMES
    }

    fn report(mut self, change: &str) {
        let frames = self.frames.len();
        if frames == 0 {
            println!("BENCH {change:<34} no frame");
            return;
        }
        let ms = |cost: Duration| cost.as_secs_f64() * 1e3;
        if std::env::var("BENCH_WORST").is_ok() {
            let mut worst: Vec<(usize, Duration)> =
                self.frames.iter().copied().enumerate().collect();
            worst.sort_by_key(|&(_, cost)| std::cmp::Reverse(cost));
            let worst: Vec<String> = worst
                .iter()
                .take(8)
                .map(|&(frame, cost)| {
                    format!("#{frame} {:.2} ms drew {}", ms(cost), self.draws[frame])
                })
                .collect();
            println!("BENCH {change:<34} worst frames: {}", worst.join(", "));
        }
        self.frames.sort();
        let total: Duration = self.frames.iter().sum();
        println!(
            "BENCH {change:<34} frames {frames:>4}   drawn a frame {:>5.1}   least {:>7.3} ms   mean {:>7.3} ms   median {:>7.3} ms   p95 {:>7.3} ms   worst {:>7.3} ms",
            self.draws.iter().sum::<usize>() as f64 / frames as f64,
            ms(self.frames[0]),
            ms(total) / frames as f64,
            ms(self.frames[frames / 2]),
            ms(self.frames[(frames * 95 / 100).min(frames - 1)]),
            ms(self.frames[frames - 1]),
        );
    }
}

fn scroll(at: gpui_kit::Point<gpui_kit::Pixels>, by: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(by))),
        ..Default::default()
    });
}

/// The whole window drawn again, nothing reused.
fn whole_window(cx: &mut VisualTestContext) -> Costs {
    let mut costs = Costs::default();
    for _ in 0..20 {
        costs.change(cx, |cx| cx.update(|window, _| window.refresh()));
    }
    costs
}

/// The pointer moving from a point to the next, each move easing what it leaves and what it
/// enters.
fn pointer_across(points: &[(f32, f32)], cx: &mut VisualTestContext) -> Costs {
    let mut costs = Costs::default();
    for &(x, y) in points {
        costs.change(cx, |cx| {
            cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
        });
        costs.settle(cx);
    }
    costs
}

fn scrolling(at: (f32, f32), cx: &mut VisualTestContext) -> Costs {
    let mut costs = Costs::default();
    let at = point(px(at.0), px(at.1));
    for step in 0..60 {
        let by = if step < 40 { -24. } else { 48. };
        costs.change(cx, |cx| scroll(at, by, cx));
        // The wheel turns a notch a frame: what the rows ease moves on between two notches.
        cx.executor().advance_clock(FRAME);
    }
    costs.settle(cx);
    costs
}

/// A search typed a character at a time, then emptied.
fn searching(cx: &mut VisualTestContext) -> Costs {
    let mut costs = Costs::default();
    for character in ["n", "u", "m", "b", "e", "r", " ", "3"] {
        costs.change(cx, |cx| cx.simulate_input(character));
        costs.settle(cx);
    }
    for _ in 0..8 {
        costs.change(cx, |cx| cx.simulate_keystrokes("backspace"));
        costs.settle(cx);
    }
    costs
}

fn drawer(board: &Entity<Board>, cx: &mut VisualTestContext) -> Costs {
    let mut costs = Costs::default();
    for step in 0..6 {
        let task_id = format!("{}-{}", step % 3, step % 2);
        costs.change(cx, |cx| {
            board.update(cx, |board, cx| board.select_task(&task_id, cx));
        });
        costs.settle(cx);
        costs.change(cx, |cx| {
            board.update(cx, |board, cx| board.close_task(cx));
        });
        costs.settle(cx);
    }
    costs
}

fn focus_search(view: &Entity<BoardView>, cx: &mut VisualTestContext) {
    view.update_in(cx, |view, window, cx| {
        view.focus_search(&FocusSearch, window, cx);
    });
    cx.run_until_parked();
}

fn switching(cx: &mut VisualTestContext) -> Costs {
    let mut costs = Costs::default();
    for layout in [ListLayout::List, ListLayout::Board, ListLayout::List] {
        costs.change(cx, |cx| switch_to(layout, cx));
        costs.settle(cx);
        // The layout left is dropped by a timer once it has slid away.
        cx.executor().advance_clock(Duration::from_millis(400));
        costs.change(cx, |cx| cx.run_until_parked());
        costs.settle(cx);
    }
    costs
}

/// Reports what the frames of `change` cost, when the run asks for it: every change, or with
/// `BENCH_ONLY` those whose name holds it, `BENCH_REPEAT` times over, to profile one alone.
fn measure(
    name: &str,
    cx: &mut VisualTestContext,
    change: impl Fn(&mut VisualTestContext) -> Costs,
) {
    let only = std::env::var("BENCH_ONLY").ok();
    if only.is_some_and(|only| !name.contains(&only)) {
        return;
    }
    let repeat = std::env::var("BENCH_REPEAT")
        .ok()
        .and_then(|repeat| repeat.parse().ok())
        .unwrap_or(1);
    take_draws();
    let mut costs = Costs::default();
    for _ in 0..repeat {
        let again = change(cx);
        costs.frames.extend(again.frames);
        costs.draws.extend(again.draws);
    }
    costs.report(name);
}

/// Takes the pointer off the List, and lets what it left settle.
fn rest_pointer(cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::none());
    Costs::default().settle(cx);
}

#[test]
#[ignore = "a benchmark: run it alone"]
fn frame_cost_of_the_open_list() {
    let mut cx = TestAppContext::single();
    let session = start_app(&mut cx);
    cx.update(bind_board_keys);
    let (view, cx) = open_list("900", &session, &mut cx);
    let board = view.read_with(cx, |view, _| view.board.clone());
    show_loaded(&board, content(), cx);
    cx.run_until_parked();
    Costs::default().settle(cx);
    let size = cx.update(|window, _| window.viewport_size());
    println!("BENCH window {size:?}, {STATUSES} Statuses of {TASKS_PER_STATUS} Tasks");

    measure("board: whole window", cx, whole_window);
    let cards: Vec<(f32, f32)> = (0..24)
        .map(|step| {
            (
                140. + 284. * (step % 4) as f32,
                260. + 110. * (step % 5) as f32,
            )
        })
        .collect();
    measure("board: pointer across cards", cx, |cx| {
        pointer_across(&cards, cx)
    });
    rest_pointer(cx);
    measure("board: a column scrolling", cx, |cx| {
        scrolling((140., 500.), cx)
    });
    measure("board: drawer in and out", cx, |cx| drawer(&board, cx));
    focus_search(&view, cx);
    measure("board: search typed", cx, searching);

    measure("switching layouts", cx, switching);
    switch_to(ListLayout::List, cx);
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    Costs::default().settle(cx);

    measure("list: whole window", cx, whole_window);
    let rows: Vec<(f32, f32)> = (0..24)
        .map(|step| {
            (
                300. + 40. * (step % 3) as f32,
                260. + 36. * (step % 14) as f32,
            )
        })
        .collect();
    measure("list: pointer across rows", cx, |cx| {
        pointer_across(&rows, cx)
    });
    rest_pointer(cx);
    measure("list: rows scrolling", cx, |cx| scrolling((400., 500.), cx));
    measure("list: drawer in and out", cx, |cx| drawer(&board, cx));
    focus_search(&view, cx);
    measure("list: search typed", cx, searching);

    let loaded = board.read_with(cx, |board, _| {
        matches!(board.state(), BoardState::Loaded(_))
    });
    assert!(loaded, "the board stayed loaded through the benchmark");
}
