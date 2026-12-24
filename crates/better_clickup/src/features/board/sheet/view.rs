//! The sheet of the selected Task: a panel that fills the window but for a margin, as ClickUp
//! opens a Task, the window dimmed around it, with two panes side by side that scroll on their
//! own (see `scrolls.rs`): the Task's name, properties, description with its images,
//! Attachments and Subtasks on the left, its Comments and the composer on the right. It comes in as the
//! choreography of `choreography.rs` says and leaves the same way backwards, and its arrows step
//! through the Tasks of the board. Escape, from whatever has the keyboard in it, or a click on the
//! scrim closes it.

use clickup::Task;
use gpui_kit::base::{Easing, Presence, Transition};
use gpui_kit::component::input::Paste;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Window, actions,
    div, px, rgb,
};

use super::choreography::{SheetFrame, sheet_frame};
use super::custom_fields::custom_fields_section;
use super::fit::WINDOW_MARGIN;
use super::property_grid::PropertyGrid;
use super::scrolls::{SheetScrolls, scroll_area};
#[cfg(test)]
use super::sections::COMPOSER_SELECTOR;
use super::sections::{
    SECTION_GAP, activity_section, checklists_section, description_section, subtasks_section,
};
use super::top_bar::TopBar;
use crate::features::board::due_date::today;
use crate::features::board::state::{Board, Refreshed, TaskPlace};
use crate::features::board::task_detail::{
    AttachmentDropZone, CommentAnchor, CommentComposer, CommentEditor, CommentInView,
    DescriptionImages, EditableDescription, EditableTitle, Shown, TaskAttachments, TaskText,
    TaskTextEditor, TextLook, activity_list, paste_attachments, paste_binding, remember_shown,
};
use crate::preferences::{Preferences, TaskOpening};
use crate::theme::metrics::{RADIUS_PANEL, sheet_shadow};
use crate::theme::motion::{OVERLAY, SLOW, fade_in};
use crate::theme::palette::colors;

actions!(task_sheet, [CloseTaskSheet]);

/// The key context of the sheet. It lies outside the Board view, whose Escape closes the drawer,
/// so the sheet closes on its own Escape.
const KEY_CONTEXT: &str = "TaskSheet";

/// Escape closes the sheet, from whichever of its fields has the keyboard, and pasting files
/// attaches them to its Task.
pub fn bind_task_sheet_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseTaskSheet, Some(KEY_CONTEXT)),
        paste_binding(KEY_CONTEXT, cx),
    ]);
}

/// How much the scrim darkens what the window shows.
const SCRIM_OPACITY: f32 = 0.32;
const TITLE_SIZE: f32 = 30.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
/// The width of the right pane, with the Comments: the left pane takes the rest of the sheet.
const ACTIVITY_WIDTH: f32 = 440.;
/// The widest the details of the Task are laid, in the middle of their pane, so that their lines
/// stay short enough to read in a wide window.
const DETAILS_MAX_WIDTH: f32 = 920.;
/// The room kept on the right of the Comments for the scrollbar over them, taken from the padding
/// of the pane so that the Comments end where the composer under them does.
const SCROLLBAR_ROOM: f32 = 10.;
/// Names the list of the Comments to the tests that measure it.
const COMMENTS_SELECTOR: &str = "task-sheet-comments";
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
    /// Where a Comment on the Task is written, kept across the Tasks the sheet shows.
    composer: Entity<CommentComposer>,
    /// Where a reply is written, at the end of the thread replied in.
    reply_composer: Entity<CommentComposer>,
    /// Where the name or the description of the Task is edited in place.
    editor: Entity<TaskTextEditor>,
    /// Where a Comment of the Authorized User is edited in place.
    comment_editor: Entity<CommentEditor>,
    /// Where the two panes are scrolled, the Comments following the newest one.
    scrolls: SheetScrolls,
    /// Brings the Comment asked for with the Task into view in the pane of the Comments.
    in_view: CommentInView,
    _subscriptions: [Subscription; 6],
}

impl TaskSheet {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |sheet, _, cx| {
            let board = sheet.board.read(cx);
            sheet.place = board.selected_task_place(cx);
            sheet.scrolls.follow(board);
            cx.notify();
        });
        // A Remote change draws the sheet again only when it touched what the sheet shows.
        let board_refreshed = cx.subscribe(&board, |sheet, _, refreshed: &Refreshed, cx| {
            let board = sheet.board.read(cx);
            let place = board.selected_task_place(cx);
            sheet.scrolls.follow(board);
            let moved = place != sheet.place;
            sheet.place = place;
            if refreshed.drawer || moved {
                cx.notify();
            }
        });
        // The arrows step through the Tasks the Filter keeps, which it counts.
        let filter = board.read(cx).filter().clone();
        let filter_changed = cx.observe(&filter, |sheet, _, cx| {
            let place = sheet.board.read(cx).selected_task_place(cx);
            if place != sheet.place {
                sheet.place = place;
                cx.notify();
            }
        });
        let preferences = Preferences::global(cx);
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        let place = board.read(cx).selected_task_place(cx);
        let composer = cx.new(|cx| CommentComposer::new(board.clone(), window, cx));
        let reply_composer = cx.new(|cx| CommentComposer::for_replies(board.clone(), window, cx));
        let editor = cx.new(|cx| TaskTextEditor::new(board.clone(), window, cx));
        let editor_changed = cx.observe(&editor, |_, _, cx| cx.notify());
        let comment_editor = cx.new(|cx| CommentEditor::new(board.clone(), window, cx));
        let comment_editor_changed = cx.observe(&comment_editor, |_, _, cx| cx.notify());
        Self {
            board,
            preferences,
            place,
            composer,
            reply_composer,
            editor,
            comment_editor,
            scrolls: SheetScrolls::new(),
            in_view: CommentInView::default(),
            _subscriptions: [
                board_changed,
                board_refreshed,
                preferences_changed,
                editor_changed,
                comment_editor_changed,
                filter_changed,
            ],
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

    /// Whether the Comments of the sheet are scrolled to their end, where the newest activity
    /// lands.
    pub fn newest_in_view(&self) -> bool {
        CommentInView::shows_newest(self.scrolls.comments())
    }

    /// Whether the sheet shows a Task: one is selected, and the Preferences open Tasks here.
    fn is_open(&self, cx: &App) -> bool {
        self.board.read(cx).selected_task_id().is_some()
            && self.preferences.read(cx).task_opening() == TaskOpening::Sheet
    }

    fn close(&mut self, _: &CloseTaskSheet, _: &mut Window, cx: &mut Context<Self>) {
        self.board.update(cx, |board, cx| board.close_task(cx));
    }

    /// The panel as `frame` places it, around `body`. It takes the pointer only while the sheet
    /// is `open`, not as it leaves.
    fn panel(&self, shown: &Shown, body: Div, frame: &SheetFrame, open: bool, cx: &App) -> Div {
        v_flex()
            .relative()
            .top(px(frame.surface_offset))
            .opacity(frame.surface_opacity)
            .size_full()
            .overflow_hidden()
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .shadow(sheet_shadow(frame.lift))
            .text_color(rgb(colors().ink))
            .debug_selector(|| PANEL_SELECTOR.to_owned())
            // A click on the panel is not one on the scrim under it.
            .when(open, |panel| panel.occlude())
            .child(TopBar::new(&shown.task, &self.board, self.place, cx))
            .child(body)
            .child(AttachmentDropZone::new(
                "task-sheet-drop",
                &self.board,
                &shown.task.id,
                px(RADIUS_PANEL),
            ))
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
        let in_view = self
            .in_view
            .take_anchor(&self.board, self.scrolls.comments(), window, cx);
        let shown = remember_shown("task-sheet-shown", &self.board, window, cx);
        let text = remember_text(&shown, window, cx);
        let (Some(shown), Some(text)) = (shown.read(cx).as_ref(), text.read(cx).as_ref()) else {
            return layer;
        };
        let frame = sheet_frame(presence.progress);
        let details = details(shown, text, &self.board, &self.editor, cx);
        let details = scroll_area(
            text.body_id.clone(),
            self.scrolls.details(),
            fade_in(details, text.fade_id.clone()),
        );
        let comments = comments(
            &shown.task,
            &self.board,
            (&self.reply_composer, &self.comment_editor),
            (&self.scrolls, in_view.as_ref()),
            cx,
        );
        let activity = activity_section(comments, &self.composer);
        let body = body(&frame, details, activity);
        layer
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::close))
            .capture_action(cx.listener(|sheet, _: &Paste, _, cx| {
                paste_attachments(&sheet.board, cx);
            }))
            .flex()
            .flex_col()
            .p(px(WINDOW_MARGIN))
            .child(scrim(&self.board, open, frame.scrim))
            .child(self.panel(shown, body, &frame, open, cx))
    }
}

/// The ink that dims what the window shows, as far in as `progress`. A click on it closes the
/// sheet. It takes the pointer only while the sheet is `open`, not as it leaves.
fn scrim(board: &Entity<Board>, open: bool, progress: f32) -> Stateful<Div> {
    let shadow: Hsla = rgb(colors().shadow).into();
    let board = board.clone();
    div()
        .id("task-sheet-scrim")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(shadow.opacity(SCRIM_OPACITY * progress))
        .when(open, |scrim| {
            scrim.occlude().on_click(move |_, _, cx| {
                board.update(cx, |board, cx| board.close_task(cx));
            })
        })
}

/// The two panes of the sheet side by side, each scrolling on its own, filling the sheet under
/// its top bar: the details take what the Comments leave. They follow the surface a beat later,
/// as `frame` says.
fn body(frame: &SheetFrame, details: Div, activity: Div) -> Div {
    h_flex()
        .flex_1()
        .items_stretch()
        .min_h_0()
        .relative()
        .top(px(frame.content_offset))
        .opacity(frame.content_opacity)
        .child(details.flex_1().min_w_0())
        .child(activity.flex_none().w(px(ACTIVITY_WIDTH)))
}

/// What the left pane shows: the name, properties, description with its images, Attachments,
/// Subtasks and Checklists of the Task, in the middle of the pane. The name and the description edit in place
/// on `editor`.
fn details(
    shown: &Shown,
    text: &SheetText,
    board: &Entity<Board>,
    editor: &Entity<TaskTextEditor>,
    cx: &App,
) -> Div {
    let task = &shown.task;
    let editing_description = editor.read(cx).is_editing(&task.id, TaskText::Description);
    let hides_empty = board.read(cx).hides_empty_fields();
    let description = description_section(
        editor,
        &task.id,
        EditableDescription::new(
            editor,
            &task.id,
            text.description.clone(),
            DescriptionImages::of(&task.id, &shown.description_images, board, cx),
            TextLook::Plain,
        ),
        editing_description,
    );
    let sections = v_flex()
        .gap(px(SECTION_GAP))
        // The Custom Fields keep the gap above them inside, to fold it away with them.
        .child(v_flex().child(description).children(custom_fields_section(
            task,
            board,
            hides_empty,
            today(),
        )))
        .children(TaskAttachments::of(&task.id, board, cx))
        .children(subtasks_section(task, board))
        .children(checklists_section(task, board));
    let details = v_flex()
        .w_full()
        .max_w(px(DETAILS_MAX_WIDTH))
        .pt(px(26.))
        .px(px(32.))
        .pb(px(30.))
        .gap(px(16.))
        .child(EditableTitle::new(
            editor,
            &task.id,
            text.name.clone(),
            TITLE_SIZE,
            TITLE_LINE_HEIGHT,
        ))
        .child(PropertyGrid::new(task, shown.status.as_ref(), board, cx))
        .child(divider())
        .child(sections);
    v_flex().items_center().child(details)
}

/// The activity of `task`, its Comments among what happened to it, as far as they are loaded,
/// scrolling in the room the right pane leaves them, with room on their right for the scrollbar,
/// to the Comment `in_view` brings into view.
fn comments(
    task: &Task,
    board: &Entity<Board>,
    editors: (&Entity<CommentComposer>, &Entity<CommentEditor>),
    (scrolls, in_view): (&SheetScrolls, Option<&CommentAnchor>),
    cx: &App,
) -> Div {
    let list = div()
        .relative()
        .pr(px(SCROLLBAR_ROOM))
        .child(activity_list(task, board, editors, in_view, cx));
    scroll_area("task-sheet-comments", scrolls.comments(), list)
        .mr(px(-SCROLLBAR_ROOM))
        .debug_selector(|| COMMENTS_SELECTOR.to_owned())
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
    div().h(px(1.)).my(px(10.)).bg(rgb(colors().border_soft))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::Duration;

    use clickup::{Attachment, BoardContent, Comment, StatusVisit};
    use gpui_kit::{
        Bounds, ClipboardItem, ExternalPaths, FileDropEvent, Image, ImageFormat, Modifiers, Pixels,
        Point, TestAppContext, VisualTestContext, point, size,
    };

    use super::super::property_grid::{ESTIMATE_SELECTOR, POINTS_SELECTOR};
    use super::*;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::{answer_comments, loaded_board};
    use crate::features::board::task_detail::{
        ACTIVITY_EVENT_SELECTOR, ASSIGNEE_CHIP_SELECTOR, ATTACHMENT_TILE_SELECTOR,
        ATTACHMENTS_SELECTOR, COMPOSER_ATTACH_SELECTOR, DESCRIPTION_IMAGES_SELECTOR,
        DESCRIPTION_SELECTOR, DROP_VEIL_SELECTOR, PENDING_TILE_SELECTOR, TITLE_SELECTOR,
        bind_task_text_editor_keys,
    };
    use crate::services::RuntimeBridge;
    use crate::session::change_filter;

    /// How long a frame lasts on a screen at 60 Hz.
    const FRAME: Duration = Duration::from_millis(16);
    /// Enough frames for the sheet to come in and for what it shows to fade in.
    const FRAMES_TO_SETTLE: usize = 40;

    /// A sheet over a window of a usual size, which opens the Task `a` of its board.
    fn sheet_window(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        sheet_window_with(task("a", "to do", 0.), cx)
    }

    /// A sheet over a window of a usual size, over a board of `a` alone, whose id is "a".
    fn sheet_window_with(
        a: Task,
        cx: &mut TestAppContext,
    ) -> (Entity<Board>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            Preferences::install(cx);
            Preferences::global(cx).update(cx, |preferences, cx| {
                preferences.set_task_opening(TaskOpening::Sheet, cx);
            });
        });
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![a],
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
                mentions: Vec::new(),
                assignment: None,
                images: Vec::new(),
            })
            .collect()
    }

    /// Whether the sheet draws the cell named `selector`.
    fn shows_property(selector: &'static str, cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds(selector).is_some()
    }

    /// The sheet open on a Task estimated at an hour, without Sprint points.
    fn sheet_of_estimated_task(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        let mut a = task("a", "to do", 0.);
        a.time_estimate = Some(Duration::from_secs(3_600));
        let (board, cx) = sheet_window_with(a, cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        (board, cx)
    }

    #[test]
    fn the_sheet_shows_an_empty_property_by_default() {
        let mut cx = TestAppContext::single();
        let (_, cx) = sheet_of_estimated_task(&mut cx);

        assert!(shows_property(POINTS_SELECTOR, cx));
    }

    #[test]
    fn hiding_empty_fields_leaves_the_empty_properties_out() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_of_estimated_task(&mut cx);

        board.update(cx, |board, cx| board.set_hides_empty_fields(true, cx));
        settle(cx);

        assert_eq!(
            (
                shows_property(POINTS_SELECTOR, cx),
                shows_property(ESTIMATE_SELECTOR, cx)
            ),
            (false, true)
        );
    }

    #[test]
    fn long_assignee_names_stay_within_their_cell() {
        let mut cx = TestAppContext::single();
        let mut a = task("a", "to do", 0.);
        a.assignees = vec![
            user("maya", "Maya Chen-Delacroix Fontaine"),
            user("theo", "Theo Martin-Beauregard"),
            user("ada", "Ada Lovelace Byron"),
        ];
        let (board, cx) = sheet_window_with(a, &mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);

        let cell = cx
            .debug_bounds("task-property-Assignees")
            .expect("the sheet draws the assignees");
        let chip = cx
            .debug_bounds(ASSIGNEE_CHIP_SELECTOR)
            .expect("the sheet draws the assignee chip");
        assert!(
            chip.right() <= cell.right(),
            "the chip ends at {:?}, past its cell at {:?}",
            chip.right(),
            cell.right()
        );
    }

    #[test]
    fn the_sheet_fills_the_window_but_for_a_margin() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);

        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);

        let margin = px(WINDOW_MARGIN);
        let window = cx.update(|window, _| window.viewport_size());
        let expected = Bounds::new(
            point(margin, margin),
            size(window.width - margin * 2., window.height - margin * 2.),
        );
        assert_eq!(panel(cx), expected);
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
    fn many_comments_scroll_inside_the_sheet_above_the_composer() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);

        answer_comments(&board, comments(40), cx);
        settle(cx);

        let room = cx
            .debug_bounds(COMMENTS_SELECTOR)
            .expect("the open sheet draws its Comments");
        let panel = panel(cx);
        assert!(
            room.bottom() < panel.bottom(),
            "{:?} reaches past {:?}",
            room.bottom(),
            panel.bottom()
        );
    }

    /// The Status `status` of no colour, reached `minutes` minutes into the day.
    fn reached(status: &str, minutes: u64) -> StatusVisit {
        StatusVisit {
            status: status.to_owned(),
            color: None,
            since: std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(minutes * 60),
        }
    }

    #[test]
    fn the_status_the_task_moved_to_shows_among_its_comments() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        answer_comments(&board, comments(2), cx);

        board.update(cx, |board, cx| {
            board.answer_status_history("a", vec![reached("to do", 0), reached("doing", 30)], cx);
        });
        settle(cx);

        assert!(cx.debug_bounds(ACTIVITY_EVENT_SELECTOR).is_some());
    }

    #[test]
    fn a_task_that_never_moved_shows_no_move_in_its_activity() {
        let mut cx = TestAppContext::single();
        let (board, cx) = sheet_window(&mut cx);
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        answer_comments(&board, comments(2), cx);

        board.update(cx, |board, cx| {
            board.answer_status_history("a", vec![reached("to do", 0)], cx);
        });
        settle(cx);

        assert!(cx.debug_bounds(ACTIVITY_EVENT_SELECTOR).is_none());
    }

    #[test]
    fn the_sheet_counts_again_the_tasks_the_filter_keeps_as_it_changes() {
        let mut cx = TestAppContext::single();
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.), task("b", "to do", 1.)],
        };
        let board = loaded_board(&mut cx, content);
        cx.update(Preferences::install);
        let sheet_board = board.clone();
        let (sheet, cx) = cx.add_window_view(|window, cx| TaskSheet::new(sheet_board, window, cx));
        board.update(cx, |board, cx| board.select_task("a", cx));
        let filter = board.read_with(cx, |board, _| board.filter().clone());

        cx.update(|_, cx| change_filter(&filter, cx, |filter| filter.set_search("task a")));
        cx.run_until_parked();

        let expected = TaskPlace {
            number: Some(1),
            count: 1,
        };
        assert_eq!(sheet.read_with(cx, |sheet, _| sheet.place), Some(expected));
    }

    /// The sheet open on the Task `a`, settled, with the keys of a field being edited bound.
    fn task_a_open(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        let (board, cx) = sheet_window(cx);
        cx.update(|_, cx| {
            bind_task_text_editor_keys(cx);
            bind_task_sheet_keys(cx);
        });
        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);
        (board, cx)
    }

    /// Clicks the middle of what `selector` names.
    fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("the sheet draws {selector}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        settle(cx);
    }

    /// The Task `a` each time the board changes from now on. The test client reaches no
    /// ClickUp, which refuses each change after the board showed it.
    fn versions_of_task_a(
        board: &Entity<Board>,
        cx: &mut VisualTestContext,
    ) -> Rc<RefCell<Vec<Task>>> {
        let versions = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&versions);
        cx.update(|_, cx| {
            cx.observe(board, move |board, cx| {
                seen.borrow_mut().extend(board.read(cx).task("a").cloned());
            })
            .detach();
        });
        versions
    }

    /// Whether the board showed the Task `a` as `shown` says at some point.
    fn showed(versions: &Rc<RefCell<Vec<Task>>>, shown: impl Fn(&Task) -> bool) -> bool {
        versions.borrow().iter().any(shown)
    }

    #[test]
    fn a_description_of_an_image_alone_shows_its_preview() {
        let mut cx = TestAppContext::single();
        // ClickUp sends no text for an image: the description reads blank but for its Markdown.
        let mut a = task("a", "to do", 0.);
        a.markdown_description = Some("![](https://files.example/a/image.png)".to_owned());
        let (board, cx) = sheet_window_with(a, &mut cx);

        board.update(cx, |board, cx| board.select_task("a", cx));
        settle(cx);

        assert!(cx.debug_bounds(DESCRIPTION_IMAGES_SELECTOR).is_some());
    }

    #[test]
    fn a_click_on_the_name_turns_it_into_a_field_that_enter_saves() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_open(&mut cx);
        let versions = versions_of_task_a(&board, cx);

        click(TITLE_SELECTOR, cx);
        cx.simulate_input(" now");
        cx.simulate_keystrokes("enter");

        assert!(showed(&versions, |task| task.name == "Task a now"));
    }

    #[test]
    fn escape_gives_up_the_new_name() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_open(&mut cx);
        let versions = versions_of_task_a(&board, cx);

        click(TITLE_SELECTOR, cx);
        cx.simulate_input(" now");
        cx.simulate_keystrokes("escape");
        // A click elsewhere saves an edit still open.
        let corner = panel(cx).origin + point(px(24.), px(24.));
        cx.simulate_click(corner, Modifiers::none());

        assert!(!showed(&versions, |task| task.name != "Task a"));
    }

    #[test]
    fn escape_closes_the_sheet_from_the_composer() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_open(&mut cx);
        // Into the field, under the padding of the composer.
        let field = cx
            .debug_bounds(COMPOSER_SELECTOR)
            .expect("the open sheet draws its composer")
            .origin
            + point(px(24.), px(24.));
        cx.simulate_click(field, Modifiers::none());
        settle(cx);

        cx.simulate_keystrokes("escape");

        let selected = board.read_with(cx, |board, _| board.selected_task_id().is_some());
        assert!(!selected);
    }

    #[test]
    fn a_description_typed_in_place_is_saved_by_a_click_elsewhere() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_open(&mut cx);
        let versions = versions_of_task_a(&board, cx);

        click(DESCRIPTION_SELECTOR, cx);
        cx.simulate_input("Queue the edits");
        let corner = panel(cx).origin + point(px(24.), px(24.));
        cx.simulate_click(corner, Modifiers::none());

        assert!(showed(&versions, |task| {
            task.description.as_deref() == Some("Queue the edits")
        }));
    }

    /// A file attached to a Task, at its own address.
    fn attached(id: &str, extension: &str) -> Attachment {
        Attachment {
            id: id.to_owned(),
            name: format!("{id}.{extension}"),
            extension: Some(extension.to_owned()),
            url: format!("https://attachments.example/{id}.{extension}"),
            thumbnail_url: None,
        }
    }

    /// The sheet open on the Task `a`, whose Attachments read as `attachments`.
    fn task_a_with(
        attachments: Vec<Attachment>,
        cx: &mut TestAppContext,
    ) -> (Entity<Board>, &mut VisualTestContext) {
        let (board, cx) = sheet_window(cx);
        board.update(cx, |board, cx| {
            board.select_task("a", cx);
            board.answer_attachments("a", attachments, cx);
        });
        settle(cx);
        (board, cx)
    }

    #[test]
    fn the_attachments_of_the_task_show_under_its_description() {
        let mut cx = TestAppContext::single();
        let (_, cx) = task_a_with(
            vec![attached("spec", "pdf"), attached("shot", "png")],
            &mut cx,
        );

        assert!(cx.debug_bounds(ATTACHMENTS_SELECTOR).is_some());
    }

    #[test]
    fn a_task_without_attachments_shows_no_section_for_them() {
        let mut cx = TestAppContext::single();
        let (_, cx) = task_a_with(Vec::new(), &mut cx);

        assert!(cx.debug_bounds(ATTACHMENTS_SELECTOR).is_none());
    }

    /// The sheet open on the Task `a`, which has no Attachment, where no file sent to ClickUp ever
    /// gets an answer.
    fn task_a_attaching(cx: &mut TestAppContext) -> (Entity<Board>, &mut VisualTestContext) {
        let (board, cx) = task_a_open(cx);
        cx.update(|_, cx| {
            RuntimeBridge::silent()
                .expect("the runtime starts")
                .install(cx);
        });
        board.update(cx, |board, cx| {
            board.answer_attachments("a", Vec::new(), cx);
        });
        settle(cx);
        (board, cx)
    }

    /// The names of the files being attached to the Task `a`.
    fn attaching(board: &Entity<Board>, cx: &mut VisualTestContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            let pending = board.pending_attachments().of("a");
            pending.map(|file| file.name.to_string()).collect()
        })
    }

    /// The keys that paste on this platform.
    fn paste_keystroke(cx: &mut VisualTestContext) -> &'static str {
        if cx.update(|_, cx| cx.platform_info().is_mac()) {
            "cmd-v"
        } else {
            "ctrl-v"
        }
    }

    /// Drags the file `spec.pdf` from outside the application over the middle of the sheet.
    fn drag_file_over(cx: &mut VisualTestContext) -> Point<Pixels> {
        let position = panel(cx).center();
        cx.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths([PathBuf::from("/files/spec.pdf")].into_iter().collect()),
        });
        settle(cx);
        position
    }

    #[test]
    fn a_file_dropped_on_the_sheet_is_attached_to_its_task() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_attaching(&mut cx);

        let position = drag_file_over(cx);
        cx.simulate_event(FileDropEvent::Submit { position });
        settle(cx);

        assert_eq!(attaching(&board, cx), ["spec.pdf"]);
        assert!(cx.debug_bounds(PENDING_TILE_SELECTOR).is_some());
    }

    #[test]
    fn a_veil_shows_while_files_are_over_the_sheet_only() {
        let mut cx = TestAppContext::single();
        let (_, cx) = task_a_attaching(&mut cx);
        let shown = |cx: &mut VisualTestContext| cx.debug_bounds(DROP_VEIL_SELECTOR).is_some();
        let before = shown(cx);

        drag_file_over(cx);
        let over = shown(cx);
        cx.simulate_event(FileDropEvent::Exited);
        settle(cx);

        assert_eq!((before, over, shown(cx)), (false, true, false));
    }

    #[test]
    fn a_screenshot_pasted_in_a_field_is_attached_to_the_task() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_attaching(&mut cx);
        click(TITLE_SELECTOR, cx);
        let screenshot = Image::from_bytes(ImageFormat::Png, vec![1, 2, 3]);
        cx.write_to_clipboard(ClipboardItem::new_image(&screenshot));

        let paste = paste_keystroke(cx);
        cx.simulate_keystrokes(paste);

        assert_eq!(attaching(&board, cx).len(), 1);
    }

    #[test]
    fn text_pasted_in_a_field_attaches_nothing() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_attaching(&mut cx);
        let versions = versions_of_task_a(&board, cx);
        click(TITLE_SELECTOR, cx);
        cx.write_to_clipboard(ClipboardItem::new_string(" now".to_owned()));

        let paste = paste_keystroke(cx);
        cx.simulate_keystrokes(paste);
        cx.simulate_keystrokes("enter");

        assert!(attaching(&board, cx).is_empty());
        assert!(showed(&versions, |task| task.name == "Task a now"));
    }

    #[test]
    fn the_paperclip_of_the_composer_attaches_the_files_picked() {
        let mut cx = TestAppContext::single();
        let (board, cx) = task_a_attaching(&mut cx);

        click(COMPOSER_ATTACH_SELECTOR, cx);
        cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/files/spec.pdf")]));
        settle(cx);

        assert_eq!(attaching(&board, cx), ["spec.pdf"]);
    }

    #[test]
    fn a_click_on_a_file_that_is_no_image_opens_it_outside_the_app() {
        let mut cx = TestAppContext::single();
        let (_, cx) = task_a_with(vec![attached("spec", "pdf")], &mut cx);

        click(ATTACHMENT_TILE_SELECTOR, cx);

        assert_eq!(
            cx.opened_url().as_deref(),
            Some("https://attachments.example/spec.pdf")
        );
    }
}
