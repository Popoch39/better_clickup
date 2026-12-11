//! The sheet of the selected Task: a panel centred over the window, the window dimmed behind it,
//! with the Task's cover, name, properties, description, Subtasks and Comments. It comes in as the
//! choreography of `choreography.rs` says and leaves the same way backwards, and its arrows step
//! through the Tasks of the board.

use clickup::Task;
use gpui_kit::base::{Easing, Presence, Transition};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Subscription, Window, div, px, relative, rgb,
};

use super::choreography::{SheetFrame, sheet_frame};
use super::cover::SheetCover;
use super::property_chips::PropertyChips;
use super::sections::{activity_section, description_section, subtasks_section};
use super::top_bar::TopBar;
use crate::features::board::card_cover::Cover;
use crate::features::board::column::attachments_request;
use crate::features::board::state::{Board, Refreshed, TaskPlace};
use crate::features::board::task_detail::{Shown, remember_shown};
use crate::preferences::{Preferences, TaskOpening};
use crate::theme::metrics::{RADIUS_PANEL, sheet_shadow};
use crate::theme::motion::{OVERLAY, SLOW, fade_in};
use crate::theme::palette::{BORDER, BORDER_SOFT, INK, SURFACE};
use crate::theme::typography::Typography as _;

/// The width of the sheet, which narrows with the window.
pub(super) const SHEET_WIDTH: f32 = 800.;
/// How tall the sheet is, in a window tall enough.
const SHEET_HEIGHT: f32 = 832.;
/// The space kept between the sheet and the edges of the window.
const WINDOW_MARGIN: f32 = 24.;
/// How much the scrim darkens what the window shows.
const SCRIM_OPACITY: f32 = 0.32;
const TITLE_SIZE: f32 = 30.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
/// The column of the Comments, at the right of the description.
const ACTIVITY_WIDTH: f32 = 248.;
const COLUMNS_GAP: f32 = 40.;
/// Names the panel to the tests that measure where it lies.
const PANEL_SELECTOR: &str = "task-sheet-panel";

/// Reads the selected Task of the board each render. It renders nothing while no Task is
/// selected and it has left, nor while the Preferences open Tasks in the drawer. A view of its
/// own, cached by the shell over the whole window: a frame of the sheet draws it again, and not
/// the board under it.
pub struct TaskSheet {
    board: Entity<Board>,
    preferences: Entity<Preferences>,
    /// Where the selected Task stands among the Tasks of the board: read again as the board
    /// changes, not on each frame of the sheet.
    place: Option<TaskPlace>,
    _subscriptions: [Subscription; 3],
}

impl TaskSheet {
    pub fn new(board: Entity<Board>, cx: &mut Context<Self>) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |sheet, _, cx| {
            sheet.place = sheet.board.read(cx).selected_task_place();
            cx.notify();
        });
        // A Remote change draws the sheet again only when it touched what the sheet shows.
        let board_refreshed = cx.subscribe(&board, |sheet, _, refreshed: &Refreshed, cx| {
            let place = sheet.board.read(cx).selected_task_place();
            let moved = place != sheet.place;
            sheet.place = place;
            if refreshed.drawer || moved {
                cx.notify();
            }
        });
        let preferences = Preferences::global(cx);
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        let place = board.read(cx).selected_task_place();
        Self {
            board,
            preferences,
            place,
            _subscriptions: [board_changed, board_refreshed, preferences_changed],
        }
    }

    /// Where the sheet lies: over the whole window. A cached view is laid out from this style,
    /// not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    /// Whether the sheet shows a Task: one is selected, and the Preferences open Tasks here.
    fn is_open(&self, cx: &App) -> bool {
        self.board.read(cx).selected_task_id().is_some()
            && self.preferences.read(cx).task_opening() == TaskOpening::Sheet
    }

    /// The panel as `frame` places it. It takes the pointer only while the sheet is `open`, not
    /// as it leaves.
    fn panel(
        &self,
        shown: &Shown,
        text: &SheetText,
        frame: &SheetFrame,
        open: bool,
        window: &Window,
        cx: &App,
    ) -> Div {
        v_flex()
            .relative()
            .top(px(frame.surface_offset))
            .opacity(frame.surface_opacity)
            .w(px(SHEET_WIDTH))
            .max_w_full()
            .h(height(window))
            .overflow_hidden()
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(RADIUS_PANEL))
            .shadow(sheet_shadow(frame.lift))
            .text_color(rgb(INK))
            .debug_selector(|| PANEL_SELECTOR.to_owned())
            // A click on the panel is not one on the scrim under it.
            .when(open, |panel| panel.occlude())
            .child(TopBar::new(&shown.task, &self.board, self.place, cx))
            .child(body(shown, text, frame, &self.board, cx))
    }
}

impl Render for TaskSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.is_open(cx);
        // The sheet takes its time to come in and leaves quicker. The clock runs at an even pace:
        // each part of the sheet eases on its own stretch of it.
        let duration = if open { SLOW } else { OVERLAY };
        let presence = Presence::new("task-sheet", open)
            .transition(Transition::new(duration).easing(Easing::Linear))
            .sample(window, cx);
        let layer = div().size_full();
        if !presence.should_render() {
            // Closed, the sheet draws nothing and takes no pointer.
            return layer;
        }
        let shown = remember_shown("task-sheet-shown", &self.board, window, cx);
        let text = remember_text(&shown, window, cx);
        let (Some(shown), Some(text)) = (shown.read(cx).as_ref(), text.read(cx).as_ref()) else {
            return layer;
        };
        let frame = sheet_frame(presence.progress);
        layer
            .flex()
            .items_center()
            .justify_center()
            .px(px(WINDOW_MARGIN))
            .child(scrim(&self.board, open, frame.scrim))
            .child(self.panel(shown, text, &frame, open, window, cx))
    }
}

/// How tall the sheet is in `window`: what the window leaves it, up to its own limit. It keeps that
/// height whatever it shows, so that it never moves as its Comments load or as it steps to
/// another Task: what it holds scrolls inside it.
fn height(window: &Window) -> Pixels {
    let available = window.viewport_size().height - px(2. * WINDOW_MARGIN);
    if available < px(SHEET_HEIGHT) {
        available
    } else {
        px(SHEET_HEIGHT)
    }
}

/// The ink that dims what the window shows, as far in as `progress`. A click on it closes the
/// sheet. It takes the pointer only while the sheet is `open`, not as it leaves.
fn scrim(board: &Entity<Board>, open: bool, progress: f32) -> Stateful<Div> {
    let ink: Hsla = rgb(INK).into();
    let board = board.clone();
    div()
        .id("task-sheet-scrim")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(ink.opacity(SCRIM_OPACITY * progress))
        .when(open, |scrim| {
            scrim.occlude().on_click(move |_, _, cx| {
                board.update(cx, |board, cx| board.close_task(cx));
            })
        })
}

/// The cover, name, properties, description, Subtasks and Comments of the Task, scrolling under
/// the top bar. They fade in again as another Task replaces them, scrolled back to the top.
fn body(
    shown: &Shown,
    text: &SheetText,
    frame: &SheetFrame,
    board: &Entity<Board>,
    cx: &App,
) -> Stateful<Div> {
    let task = &shown.task;
    let columns = h_flex()
        .items_start()
        .gap(px(COLUMNS_GAP))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(26.))
                .child(description_section(text.description.clone()))
                .children(subtasks_section(task.subtasks)),
        )
        .child(
            div()
                .flex_none()
                .w(px(ACTIVITY_WIDTH))
                .child(activity_section(board, cx)),
        );
    let details = v_flex()
        .pt(px(26.))
        .px(px(32.))
        .pb(px(30.))
        .gap(px(16.))
        .child(title(text.name.clone()))
        .child(PropertyChips::new(task, shown.status.as_ref()))
        .child(divider())
        .child(columns);
    // The content follows the surface a beat later, and fades in again as another Task replaces
    // it.
    let content = v_flex()
        .relative()
        .top(px(frame.content_offset))
        .opacity(frame.content_opacity)
        .child(cover(&task.id, board, cx))
        .child(details);
    div()
        .id(text.body_id.clone())
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(fade_in(content, text.fade_id.clone()))
}

/// The room of the cover of the Task `task_id`, which holds it once its Attachments are read and
/// hold an image. A Task opened from the Command palette, whose card never showed, asks for them
/// here.
fn cover(task_id: &str, board: &Entity<Board>, cx: &App) -> AnyElement {
    let attachments = board.read(cx).attachments();
    if !attachments.is_asked(task_id) {
        return attachments_request(board.clone(), task_id.to_owned()).into_any_element();
    }
    let cover = attachments
        .of(task_id)
        .and_then(|read| Cover::of(read, attachments.is_fresh(task_id)));
    SheetCover::new(task_id, cover).into_any_element()
}

fn title(name: SharedString) -> Div {
    div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .child(name)
}

/// The text and ids of the shown Task the sheet draws, made once as the Task changes rather than
/// on each frame of the sheet.
struct SheetText {
    task_id: String,
    body_id: SharedString,
    fade_id: SharedString,
    name: SharedString,
    description: Option<SharedString>,
}

impl SheetText {
    fn of(task: &Task) -> Self {
        Self {
            task_id: task.id.clone(),
            body_id: SharedString::from(format!("task-sheet-body-{}", task.id)),
            fade_id: SharedString::from(format!("task-sheet-{}", task.id)),
            name: SharedString::from(task.name.clone()),
            description: task.description.clone().map(SharedString::from),
        }
    }

    /// Whether this is still the text of `task`.
    fn shows(&self, task: &Task) -> bool {
        self.task_id == task.id
            && self.name.as_ref() == task.name
            && self.description.as_deref() == task.description.as_deref()
    }
}

/// The text of the Task `shown` holds, made again only when that Task changes.
fn remember_text(
    shown: &Entity<Option<Shown>>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Option<SheetText>> {
    let remembered = window.use_keyed_state("task-sheet-text", cx, |_, _| None::<SheetText>);
    let fresh = shown.read(cx).as_ref().and_then(|shown| {
        let current = remembered.read(cx).as_ref();
        let stale = !current.is_some_and(|text| text.shows(&shown.task));
        stale.then(|| SheetText::of(&shown.task))
    });
    if let Some(fresh) = fresh {
        remembered.update(cx, |text, _| *text = Some(fresh));
    }
    remembered
}

/// The line between the properties and the sections under them.
fn divider() -> Div {
    div().h(px(1.)).my(px(10.)).bg(rgb(BORDER_SOFT))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::{BoardContent, Comment};
    use gpui_kit::{Bounds, TestAppContext, VisualTestContext, size};

    use super::*;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::{answer_comments, loaded_board};

    /// How long a frame lasts on a screen at 60 Hz.
    const FRAME: Duration = Duration::from_millis(16);
    /// Enough frames for the sheet to come in and for what it shows to fade in.
    const FRAMES_TO_SETTLE: usize = 40;

    /// A sheet over a window of a usual size, which opens the Task `a` of its board.
    fn sheet_window(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            Preferences::install(cx);
            Preferences::global(cx).update(cx, |preferences, cx| {
                preferences.set_task_opening(TaskOpening::Sheet, cx);
            });
        });
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        let board = loaded_board(cx, content);
        let sheet_board = board.clone();
        let (_, cx) = cx.add_window_view(|_, cx| TaskSheet::new(sheet_board, cx));
        cx.simulate_resize(size(px(1400.), px(1000.)));
        (board, cx)
    }

    /// Lets the sheet move as far as it will, one frame after the other.
    fn settle(cx: &mut VisualTestContext) {
        for _ in 0..FRAMES_TO_SETTLE {
            cx.executor().advance_clock(FRAME);
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
    }

    /// Where the panel of the sheet lies in the window.
    fn panel(cx: &mut VisualTestContext) -> Bounds<Pixels> {
        cx.debug_bounds(PANEL_SELECTOR)
            .expect("the open sheet draws its panel")
    }

    /// As many Comments as `count`, each long enough to wrap in the column of the activity.
    fn comments(count: usize) -> Vec<Comment> {
        (0..count)
            .map(|index| Comment {
                id: index.to_string(),
                author: user("ada", "Ada"),
                date: None,
                text: "A Comment long enough to wrap over a few lines of the column".to_owned(),
                reply_count: 0,
            })
            .collect()
    }

    #[test]
    fn the_sheet_stays_in_place_as_its_comments_load() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        let while_loading = panel(cx);

        answer_comments(&board, comments(6), cx);
        settle(cx);

        assert_eq!(panel(cx), while_loading);
    }
}
