//! The drawer of the selected Task: a panel that slides in over the right of the Board view with
//! the Task's id, name, properties and description, and slides out as it closes. Clicking
//! another card swaps what it shows.

use clickup::{Status, Task};
use gpui_kit::base::Presence;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Subscription, Window, div, px, relative, rgb,
};

use super::comments::CommentsSection;
use super::description::Description;
use super::properties::TaskProperties;
use crate::components::CloseButton;
use crate::features::board::state::{Board, Refreshed};
use crate::theme::metrics::{DRAWER_WIDTH, RADIUS_DRAWER, drawer_shadow};
use crate::theme::motion::{self, SLIDE, fade_in};
use crate::theme::palette::{BORDER, INK, MUTED, SURFACE};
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
/// selected and it has slid out. A view of its own, cached by the Board view: a frame of its
/// slide draws the drawer again and not the board under it.
pub struct TaskDrawer {
    board: Entity<Board>,
    _board_changed: Subscription,
    _board_refreshed: Subscription,
}

impl TaskDrawer {
    pub fn new(board: Entity<Board>, cx: &mut Context<Self>) -> Self {
        // A cached view draws again only once it is notified: reading the board is not enough.
        let board_changed = cx.observe(&board, |_, _, cx| cx.notify());
        // A Remote change draws the drawer again only when it touched what the drawer shows.
        let board_refreshed = cx.subscribe(&board, |_, _, refreshed: &Refreshed, cx| {
            if refreshed.drawer {
                cx.notify();
            }
        });
        Self {
            board,
            _board_changed: board_changed,
            _board_refreshed: board_refreshed,
        }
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

/// The Task the drawer shows and the Status of the board it is at. The drawer keeps the last one
/// while it slides out, after the Task is closed.
struct Shown {
    task: Task,
    status: Option<Status>,
}

impl Render for TaskDrawer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // It stays open while the board loads again, on the Task it showed.
        let open = self.board.read(cx).selected_task_id().is_some();
        let presence = Presence::new("task-drawer", open)
            .transition(motion::eased(SLIDE))
            .sample(window, cx);
        let shown = remember_shown(&self.board, window, cx);
        // The panel slides inside the place of the drawer.
        let layer = div().size_full();
        match shown.read(cx).as_ref().filter(|_| presence.should_render()) {
            Some(shown) => layer.child(panel(shown, &self.board, presence.progress)),
            None => layer,
        }
    }
}

/// The Task the drawer shows: the selected one, else the last one it showed.
fn remember_shown(
    board: &Entity<Board>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Option<Shown>> {
    let remembered = window.use_keyed_state("task-drawer-shown", cx, |_, _| None::<Shown>);
    let fresh = {
        let board = board.read(cx);
        board.selected_task().and_then(|task| {
            let status = board.selected_task_status();
            let unchanged = remembered
                .read(cx)
                .as_ref()
                .is_some_and(|shown| shown.task == *task && shown.status.as_ref() == status);
            // Cloned only when the Task changes, not on every frame of a slide.
            (!unchanged).then(|| Shown {
                task: task.clone(),
                status: status.cloned(),
            })
        })
    };
    if let Some(fresh) = fresh {
        remembered.update(cx, |shown, _| *shown = Some(fresh));
    }
    remembered
}

/// The panel, faded in and slid towards its place by `progress` from 0 to 1.
fn panel(shown: &Shown, board: &Entity<Board>, progress: f32) -> Stateful<Div> {
    v_flex()
        .id("task-drawer")
        .relative()
        .left(px(SLIDE_DISTANCE * (1. - progress)))
        .size_full()
        .opacity(progress)
        .overflow_hidden()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(RADIUS_DRAWER))
        .shadow(drawer_shadow())
        .text_color(rgb(INK))
        // The board under the drawer takes no pointer through it.
        .occlude()
        .child(header(&shown.task, board))
        .child(body(shown, board))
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
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(ID_SIZE))
                .text_color(rgb(MUTED))
                .child(id),
        )
        .child(close)
}

/// The name of the Task, its properties, its description and its Comments, scrolling under the
/// header. They fade in again as another Task replaces them.
fn body(shown: &Shown, board: &Entity<Board>) -> Stateful<Div> {
    let task = &shown.task;
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .child(task.name.clone());
    let sections = v_flex()
        .gap(px(SECTION_GAP))
        .pt(px(8.))
        .px(px(20.))
        .pb(px(20.))
        .child(title)
        .child(TaskProperties::new(task, shown.status.as_ref()))
        .child(Description::new(task.description.as_deref()))
        .child(CommentsSection::new(board));
    div()
        .id("task-drawer-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(fade_in(
            sections,
            SharedString::from(format!("task-drawer-{}", task.id)),
        ))
}
