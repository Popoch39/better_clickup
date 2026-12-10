//! What a frame of the Board view costs: how long gpui takes to render, lay out and paint the
//! frames of the changes a user causes most. Drawn in a headless window, so the cost is that of
//! the CPU side of a frame; the text system of a test shapes no glyph.
//!
//! `cargo test --release -p better_clickup frame_cost -- --ignored --nocapture`
//!
//! With `BENCH_CARD_MAP=1` it also prints which card answers a click at each point of a grid,
//! to check that two builds lay the board out alike.

use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{BoardContent, Client, List, Priority, Status, StatusKind, SubtaskProgress};
use gpui_kit::{
    Entity, Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase,
    VisualTestContext, point, px,
};

use super::fixtures::{task, user};
use super::view::BoardView;
use crate::services::RuntimeBridge;
use crate::session::SelectedList;

const STATUSES: usize = 6;
const TASKS_PER_STATUS: usize = 40;
/// The time between two frames of a 120 Hz screen.
const FRAME: Duration = Duration::from_micros(8_333);
/// How many frames of a change are drawn: longer than the slowest transition of the design.
const FRAMES: usize = 40;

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
            task.description = Some("A description of a few words, as most Tasks have.".repeat(4));
            tasks.push(task);
        }
    }
    BoardContent { statuses, tasks }
}

fn selected() -> SelectedList {
    SelectedList {
        list: List {
            id: "1".to_owned(),
            name: "Roadmap".to_owned(),
        },
        space_name: "Product".to_owned(),
        folder_name: Some("2026".to_owned()),
    }
}

/// Draws the window and answers how long it took.
fn draw(cx: &mut VisualTestContext) -> Duration {
    cx.update(|window, cx| {
        let start = Instant::now();
        window.draw(cx).clear(cx);
        start.elapsed()
    })
}

/// Draws the frames that follow a change, one screen frame apart, and answers the cost of
/// those something asked for.
fn frames(cx: &mut VisualTestContext) -> Vec<Duration> {
    let mut costs = vec![draw(cx)];
    for _ in 0..FRAMES {
        cx.executor().advance_clock(FRAME);
        let asked = cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        if asked == 0 {
            break;
        }
        costs.push(draw(cx));
    }
    costs
}

/// Prints which card answers a click at each point of a grid over the window: the same map
/// from two builds means the cards lie at the same places in both.
fn card_map(view: &Entity<BoardView>, cx: &mut VisualTestContext) {
    for row in 0..27 {
        // Below the header of the List, whose "Updated" label loads the board again.
        let y = 180. + 33. * row as f32;
        let mut line = String::new();
        for column in 0..36 {
            let x = 20. + 53. * column as f32;
            cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
            draw(cx);
            cx.simulate_click(point(px(x), px(y)), Modifiers::none());
            let hit = cx.update(|_, cx| {
                let board = view.read(cx).board().clone();
                let hit = board.read(cx).selected_task_id().map(str::to_owned);
                board.update(cx, |board, cx| board.close_task(cx));
                hit
            });
            // Lets the drawer slide out, so that it covers nothing at the next click.
            cx.executor().advance_clock(Duration::from_millis(400));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            draw(cx);
            line.push_str(&format!("{:>5}", hit.as_deref().unwrap_or(".")));
        }
        println!("MAP {y:>5} {line}");
    }
}

fn report(change: &str, mut costs: Vec<Duration>) {
    let frames = costs.len();
    costs.sort();
    let median = costs[frames / 2];
    let worst = costs[frames - 1];
    println!(
        "BENCH {change:<28} frames {frames:>3}   median {:>7.3} ms   worst {:>7.3} ms",
        median.as_secs_f64() * 1e3,
        worst.as_secs_f64() * 1e3,
    );
}

#[test]
#[ignore = "a benchmark: run it alone, in release"]
fn frame_cost_of_the_board() {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::install(cx).ok();
        RuntimeBridge::new().unwrap().install(cx);
    });
    // Nothing listens there: the board is given its content below instead.
    let client = Client::with_personal_api_token("pk_bench", Some("http://127.0.0.1:9")).unwrap();
    let (view, cx) = cx.add_window_view(|_, cx| BoardView::new(selected(), Arc::new(client), cx));
    cx.update(|_, cx| {
        let board = view.read(cx).board().clone();
        board.update(cx, |board, cx| board.set_loaded(content(), cx));
    });
    cx.run_until_parked();
    // Lets the board rise in, then settles.
    frames(cx);
    let size = cx.update(|window, _| window.viewport_size());
    println!("BENCH window {size:?}, {STATUSES} Statuses of {TASKS_PER_STATUS} Tasks");

    let mut whole = Vec::new();
    for _ in 0..20 {
        cx.update(|window, _| window.refresh());
        whole.push(draw(cx));
    }
    report("whole window", whole);

    // Over a card of the first column, then of the second, and so on: each move eases the card
    // left and the card entered.
    let mut hover = Vec::new();
    for step in 0..12 {
        let x = 100. + 284. * (step % 4) as f32;
        let y = 260. + 40. * (step % 3) as f32;
        cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
        let costs = frames(cx);
        assert!(costs.len() > 3, "the pointer at {x},{y} eased no card");
        hover.extend(costs);
    }
    report("card under the pointer", hover);

    let mut scroll = Vec::new();
    for _ in 0..30 {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(400.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-24.))),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        scroll.push(draw(cx));
    }
    report("column scrolling", scroll);

    let mut drawer = Vec::new();
    for step in 0..6 {
        cx.simulate_click(
            point(px(100. + 284. * (step % 2) as f32), px(300.)),
            Modifiers::none(),
        );
        let costs = frames(cx);
        assert!(costs.len() > 3, "the click opened no drawer");
        drawer.extend(costs);
        cx.update(|_, cx| {
            let board = view.read(cx).board().clone();
            board.update(cx, |board, cx| board.close_task(cx));
        });
        drawer.extend(frames(cx));
    }
    report("drawer sliding in and out", drawer);
    // To compare the layout of two builds: slow, so only when asked for.
    if std::env::var_os("BENCH_CARD_MAP").is_some() {
        card_map(&view, cx);
    }
}
