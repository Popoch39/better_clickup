//! The drawer of the selected Task: a panel that slides in over the right of the Board view with
//! the Task's id, name, properties and description, and slides out as it closes. Clicking
//! another card swaps what it shows.

use clickup::Task;
use gpui_kit::base::Presence;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Window, div, px,
    rgb,
};

use super::properties::TaskProperties;
use crate::components::CloseButton;
use crate::features::board::state::{Board, Refreshed};
use crate::features::board::task_detail::{
    ActivitySection, AttachmentDropZone, ChecklistList, CommentAnchor, CommentComposer,
    CommentEditor, CommentInView, DescriptionImages, EditableDescription, EditableTitle, Shown,
    SubtaskList, TaskAttachments, TaskTextEditor, TextLook, remember_shown,
};
use crate::preferences::{Preferences, TaskOpening};
use crate::theme::metrics::{DRAWER_WIDTH, RADIUS_DRAWER, drawer_shadow};
use crate::theme::motion::{self, SLIDE, fade_in};
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// How far right of its place the drawer starts as it slides in, and ends as it slides out.
const SLIDE_DISTANCE: f32 = 32.;
const ID_SIZE: f32 = 13.;
const TITLE_SIZE: f32 = 24.;
const TITLE_LINE_HEIGHT: f32 = 1.2;
const CLOSE_SIDE: f32 = 32.;
const CLOSE_ICON_SIZE: f32 = 16.;
/// The space between the title, the properties and the description.
const SECTION_GAP: f32 = 18.;

/// Reads the selected Task of the board each render. It renders nothing while no Task is
/// selected and it has slid out, nor while the Preferences open Tasks in the sheet. A view of its
/// own, cached by the Board view: a frame of its slide draws the drawer again and not the board
/// under it.
pub struct TaskDrawer {
    board: Entity<Board>,
    preferences: Entity<Preferences>,
    /// Where a Comment on the Task is written, kept across the Tasks the drawer shows.
    composer: Entity<CommentComposer>,
    /// Where a reply is written, at the end of the thread replied in.
    reply_composer: Entity<CommentComposer>,
    /// Where the name or the description of the Task is edited in place.
    editor: Entity<TaskTextEditor>,
    /// Where a Comment of the Authorized User is edited in place.
    comment_editor: Entity<CommentEditor>,
    /// Where the body is scrolled, which brings the Comment asked for into view.
    body_scroll: ScrollHandle,
    in_view: CommentInView,
    _board_changed: Subscription,
    _editor_changed: Subscription,
    _comment_editor_changed: Subscription,
    _board_refreshed: Subscription,
    _preferences_changed: Subscription,
}

impl TaskDrawer {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |_, _, cx| cx.notify());
        // A Remote change draws the drawer again only when it touched what the drawer shows.
        let board_refreshed = cx.subscribe(&board, |_, _, refreshed: &Refreshed, cx| {
            if refreshed.drawer {
                cx.notify();
            }
        });
        let preferences = Preferences::global(cx);
        let preferences_changed = cx.observe(&preferences, |_, _, cx| cx.notify());
        let composer = cx.new(|cx| CommentComposer::new(board.clone(), window, cx));
        let reply_composer = cx.new(|cx| CommentComposer::for_replies(board.clone(), window, cx));
        let editor = cx.new(|cx| TaskTextEditor::new(board.clone(), window, cx));
        let editor_changed = cx.observe(&editor, |_, _, cx| cx.notify());
        let comment_editor = cx.new(|cx| CommentEditor::new(board.clone(), window, cx));
        let comment_editor_changed = cx.observe(&comment_editor, |_, _, cx| cx.notify());
        Self {
            board,
            preferences,
            composer,
            reply_composer,
            editor,
            comment_editor,
            body_scroll: ScrollHandle::new(),
            in_view: CommentInView::default(),
            _board_changed: board_changed,
            _editor_changed: editor_changed,
            _comment_editor_changed: comment_editor_changed,
            _board_refreshed: board_refreshed,
            _preferences_changed: preferences_changed,
        }
    }

    /// Whether the body of the drawer is scrolled to its end, where the newest activity lands.
    pub fn newest_in_view(&self) -> bool {
        CommentInView::shows_newest(&self.body_scroll)
    }

    /// Whether the drawer shows a Task: one is selected, and the Preferences open Tasks here.
    fn is_open(&self, cx: &Context<Self>) -> bool {
        self.board.read(cx).selected_task_id().is_some()
            && self.preferences.read(cx).task_opening() == TaskOpening::Drawer
    }

    /// Where the drawer lies: over the right of the Board view, as high as it. A cached view is
    /// laid out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(px(DRAWER_WIDTH))
            .max_w_full()
    }
}

impl Render for TaskDrawer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // It stays open while the board loads again, on the Task it showed.
        let open = self.is_open(cx);
        let presence = Presence::new("task-drawer", open)
            .transition(motion::eased(SLIDE))
            .sample(window, cx);
        // The panel slides inside the place of the drawer.
        let layer = div().size_full();
        if !presence.should_render() {
            return layer;
        }
        let shown = remember_shown("task-drawer-shown", &self.board, window, cx);
        let in_view = self
            .in_view
            .take_anchor(&self.board, &self.body_scroll, window, cx);
        match shown.read(cx).as_ref() {
            Some(shown) => layer.child(panel(
                shown,
                &self.board,
                &Editors {
                    composers: [&self.composer, &self.reply_composer],
                    editor: &self.editor,
                    comment_editor: &self.comment_editor,
                },
                Scrolled {
                    handle: &self.body_scroll,
                    in_view: in_view.as_ref(),
                },
                presence.progress,
                cx,
            )),
            None => layer,
        }
    }
}

/// Where the drawer writes: the `composers` of a Comment and of a reply, the `editor` of the
/// name and the description, and the `comment_editor` of the Authorized User's own Comments.
struct Editors<'a> {
    composers: [&'a Entity<CommentComposer>; 2],
    editor: &'a Entity<TaskTextEditor>,
    comment_editor: &'a Entity<CommentEditor>,
}

/// How the body scrolls: with `handle`, to the Comment `in_view` brings into view.
#[derive(Clone, Copy)]
struct Scrolled<'a> {
    handle: &'a ScrollHandle,
    in_view: Option<&'a CommentAnchor>,
}

/// The panel, faded in and slid towards its place by `progress` from 0 to 1.
fn panel(
    shown: &Shown,
    board: &Entity<Board>,
    editors: &Editors<'_>,
    scrolled: Scrolled<'_>,
    progress: f32,
    cx: &App,
) -> Stateful<Div> {
    v_flex()
        .id("task-drawer")
        .relative()
        .left(px(SLIDE_DISTANCE * (1. - progress)))
        .size_full()
        .opacity(progress)
        .overflow_hidden()
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .rounded(px(RADIUS_DRAWER))
        .shadow(drawer_shadow())
        .text_color(rgb(colors().ink))
        // The board under the drawer takes no pointer through it.
        .occlude()
        .child(header(&shown.task, board))
        .child(body(shown, board, editors, scrolled, cx))
        .child(AttachmentDropZone::new(
            "task-drawer-drop",
            board,
            &shown.task.id,
            px(RADIUS_DRAWER),
        ))
}

/// The id of the Task, and the button that closes the drawer.
fn header(task: &Task, board: &Entity<Board>) -> Div {
    let id: SharedString = task.custom_id.as_ref().unwrap_or(&task.id).clone().into();
    let board = board.clone();
    let close = CloseButton::new("task-drawer-close", px(CLOSE_SIDE), px(CLOSE_ICON_SIZE))
        .on_click(move |_, _, cx| board.update(cx, |board, cx| board.close_task(cx)));
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .pt(px(14.))
        .pr(px(14.))
        .pl(px(20.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .data_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(ID_SIZE))
                .text_color(rgb(colors().muted))
                .child(id),
        )
        .child(close)
}

/// The name of the Task, its properties, its description, its Attachments and its Comments with
/// the `composers` of a Comment and of a reply, scrolling under the header. The name and the description edit in place. They fade in again
/// as another Task replaces them.
fn body(
    shown: &Shown,
    board: &Entity<Board>,
    editors: &Editors<'_>,
    scrolled: Scrolled<'_>,
    cx: &App,
) -> Stateful<Div> {
    let Editors {
        composers: [composer, reply_composer],
        editor,
        comment_editor,
    } = *editors;
    let task = &shown.task;
    let title = EditableTitle::new(
        editor,
        &task.id,
        task.name.clone().into(),
        TITLE_SIZE,
        TITLE_LINE_HEIGHT,
    );
    let description = EditableDescription::new(
        editor,
        &task.id,
        task.description.clone().map(SharedString::from),
        DescriptionImages::of(&task.id, &shown.description_images, board, cx),
        TextLook::Well,
    );
    let sections = v_flex()
        .gap(px(SECTION_GAP))
        .pt(px(8.))
        .px(px(20.))
        .pb(px(20.))
        .child(title)
        .child(TaskProperties::new(task, shown.status.as_ref(), board))
        .children(SubtaskList::of(&task.subtask_list, board))
        .child(description)
        .children(TaskAttachments::of(&task.id, board, cx))
        .children(ChecklistList::of(task, board))
        .child(ActivitySection::new(
            task,
            board,
            (reply_composer, comment_editor),
            scrolled.in_view,
            cx,
        ))
        .child(composer.clone());
    div()
        .id("task-drawer-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scrolled.handle)
        .child(fade_in(
            sections,
            SharedString::from(format!("task-drawer-{}", task.id)),
        ))
}
