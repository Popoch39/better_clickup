//! The sheet of the selected Task: a panel standing a little under the top of the window, the
//! window dimmed behind it, as tall as what it shows (see `fit.rs`), with the Task's cover, name, properties, description, Subtasks and Comments. It comes in as the
//! choreography of `choreography.rs` says and leaves the same way backwards, and its arrows step
//! through the Tasks of the board.

use clickup::Task;
use gpui_kit::base::{Easing, Presence, Transition, transition};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    Stateful, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Window,
    div, px, relative, rgb,
};

use super::choreography::{SheetFrame, sheet_frame};
use super::comments_scroll::CommentsScroll;
use super::cover::SheetCover;
use super::fit::{
    ContentHeight, WINDOW_MARGIN, comments_max_height, max_height, min_height, top,
};
use super::property_chips::PropertyChips;
use super::sections::{activity_section, description_section, subtasks_section};
use super::top_bar::TopBar;
use crate::features::board::card_cover::Cover;
use crate::features::board::column::attachments_request;
use crate::features::board::state::{Board, Refreshed, TaskPlace};
use crate::features::board::task_detail::{CommentComposer, Shown, remember_shown};
use crate::preferences::{Preferences, TaskOpening};
use crate::theme::metrics::{RADIUS_PANEL, sheet_shadow};
use crate::theme::motion::{OVERLAY, SLIDE, SLOW, eased, fade_in};
use crate::theme::palette::{BORDER, BORDER_SOFT, INK, SURFACE};
use crate::theme::typography::Typography as _;

/// The width of the sheet, which narrows with the window.
pub(super) const SHEET_WIDTH: f32 = 1000.;
/// How much the scrim darkens what the window shows.
const SCRIM_OPACITY: f32 = 0.32;
const TITLE_SIZE: f32 = 30.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
/// How the width of the columns is shared: the description and the Subtasks on the left, the
/// Comments on the right, wide enough to read.
const MAIN_SHARE: f32 = 3.;
const ACTIVITY_SHARE: f32 = 2.;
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
    /// The height of what the sheet shows, which its own height eases towards.
    content_height: ContentHeight,
    /// Where a Comment on the Task is written, kept across the Tasks the sheet shows.
    composer: Entity<CommentComposer>,
    /// Where the Comments are scrolled, following the newest one.
    comments_scroll: CommentsScroll,
    _subscriptions: [Subscription; 3],
}

impl TaskSheet {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |sheet, _, cx| {
            let board = sheet.board.read(cx);
            sheet.place = board.selected_task_place();
            sheet.comments_scroll.follow(board);
            cx.notify();
        });
        // A Remote change draws the sheet again only when it touched what the sheet shows.
        let board_refreshed = cx.subscribe(&board, |sheet, _, refreshed: &Refreshed, cx| {
            let board = sheet.board.read(cx);
            let place = board.selected_task_place();
            sheet.comments_scroll.follow(board);
            let moved = place != sheet.place;
            sheet.place = place;
            if refreshed.drawer || moved {
                cx.notify();
            }
        });
        let preferences = Preferences::global(cx);
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        let place = board.read(cx).selected_task_place();
        let composer = cx.new(|cx| CommentComposer::new(board.clone(), window, cx));
        Self {
            board,
            preferences,
            place,
            content_height: ContentHeight::new(cx.entity_id()),
            composer,
            comments_scroll: CommentsScroll::new(),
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

    /// The height the body of the sheet eases to: that of what it shows, once it has been
    /// measured. The sheet opens at its own height at once, and glides to the next one.
    fn body_height(&self, window: &mut Window, cx: &mut App) -> Option<Pixels> {
        let measured = f32::from(self.content_height.get()?);
        let height = transition("task-sheet-body-height", measured, eased(SLIDE), window, cx);
        Some(px(height))
    }

    /// The panel as `frame` places it, around `body`. It takes the pointer only while the sheet
    /// is `open`, not as it leaves.
    fn panel(
        &self,
        shown: &Shown,
        body: Stateful<Div>,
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
            .min_h(min_height(window))
            .max_h(max_height(window))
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
            .child(body)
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
            self.content_height.forget();
            return layer;
        }
        let shown = remember_shown("task-sheet-shown", &self.board, window, cx);
        let text = remember_text(&shown, window, cx);
        let body_height = self.body_height(window, cx);
        let (Some(shown), Some(text)) = (shown.read(cx).as_ref(), text.read(cx).as_ref()) else {
            return layer;
        };
        let frame = sheet_frame(presence.progress);
        let fit = BodyFit {
            height: body_height,
            probe: self.content_height.probe().into_any_element(),
        };
        let comments = self
            .comments_scroll
            .list(&self.board, comments_max_height(window), cx);
        let activity = activity_section(comments, &self.composer);
        let body = body(shown, text, &frame, fit, &self.board, activity, cx);
        // Under the top of the window rather than centred: what the sheet shows grows or shrinks
        // from its bottom edge, and its top never moves.
        layer
            .flex()
            .flex_col()
            .items_center()
            .pt(top(window))
            .px(px(WINDOW_MARGIN))
            .child(scrim(&self.board, open, frame.scrim))
            .child(self.panel(shown, body, &frame, open, window, cx))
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

/// What the body of the sheet needs to fit what it shows.
struct BodyFit {
    /// The height it eases to, once what it shows has been measured; until then, its own.
    height: Option<Pixels>,
    /// Measures what it shows, as it is laid out.
    probe: AnyElement,
}

/// The cover, name, properties, description, Subtasks and Comments of the Task, scrolling under
/// the top bar, in a body as tall as `fit` says, within the bounds of the sheet. They fade in
/// again as another Task replaces them, scrolled back to the top. The Comments, in `activity`,
/// scroll on their own.
fn body(
    shown: &Shown,
    text: &SheetText,
    frame: &SheetFrame,
    fit: BodyFit,
    board: &Entity<Board>,
    activity: Div,
    cx: &App,
) -> Stateful<Div> {
    let task = &shown.task;
    let columns = h_flex()
        .items_start()
        .gap(px(COLUMNS_GAP))
        .child(
            v_flex()
                .flex_basis(px(0.))
                .flex_grow(MAIN_SHARE)
                .min_w_0()
                .gap(px(26.))
                .child(description_section(text.description.clone()))
                .children(subtasks_section(task.subtasks)),
        )
        .child(
            div()
                .flex_basis(px(0.))
                .flex_grow(ACTIVITY_SHARE)
                .min_w_0()
                .child(activity),
        );
    let details = v_flex()
        .pt(px(26.))
        .px(px(32.))
        .pb(px(30.))
        .gap(px(16.))
        .child(title(text.name.clone()))
        .child(PropertyChips::new(task, shown.status.as_ref(), board))
        .child(divider())
        .child(columns);
    // The content follows the surface a beat later, and fades in again as another Task replaces
    // it.
    let content = v_flex()
        .relative()
        .top(px(frame.content_offset))
        .opacity(frame.content_opacity)
        .child(cover(&task.id, board, cx))
        .child(details)
        .child(fit.probe);
    let scroll = div().id(text.body_id.clone()).min_h_0().overflow_y_scroll();
    // It grows to the shortest height of the sheet, and shrinks to the tallest one.
    match fit.height {
        Some(height) => scroll.flex_basis(height).flex_grow(1.).flex_shrink(1.),
        None => scroll.flex_1(),
    }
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
    use crate::features::board::sheet::comments_scroll::COMMENTS_SELECTOR;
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
        let (_, cx) = cx.add_window_view(|window, cx| TaskSheet::new(sheet_board, window, cx));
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

    /// Draws the next `frames` frames.
    fn advance(frames: usize, cx: &mut VisualTestContext) {
        for _ in 0..frames {
            cx.executor().advance_clock(FRAME);
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
    }

    #[test]
    fn a_task_with_little_to_show_opens_a_sheet_shorter_than_the_window_allows() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);

        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);

        let tallest = cx.update(|window, _| max_height(window));
        assert!(panel(cx).size.height < tallest);
    }

    #[test]
    fn the_top_of_the_sheet_stays_in_place_as_its_comments_load() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        let while_loading = panel(cx);

        answer_comments(&board, comments(8), cx);
        settle(cx);

        assert_eq!(panel(cx).origin, while_loading.origin);
    }

    #[test]
    fn many_comments_scroll_on_their_own_under_the_height_the_window_sets() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);

        answer_comments(&board, comments(40), cx);
        settle(cx);

        let list = cx
            .debug_bounds(COMMENTS_SELECTOR)
            .expect("the open sheet draws its Comments");
        let tallest = cx.update(|window, _| comments_max_height(window));
        assert!(list.size.height <= tallest, "{:?} > {tallest:?}", list.size.height);
    }

    #[test]
    fn the_sheet_glides_down_to_its_comments_rather_than_jumping() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        let while_loading = panel(cx).size.height;

        // Few enough Comments for the sheet to grow without reaching its tallest height.
        answer_comments(&board, comments(4), cx);
        advance(2, cx);
        let gliding = panel(cx).size.height;
        settle(cx);
        let loaded = panel(cx).size.height;

        assert!(
            while_loading < gliding && gliding < loaded,
            "{while_loading:?} < {gliding:?} < {loaded:?}"
        );
    }
}
