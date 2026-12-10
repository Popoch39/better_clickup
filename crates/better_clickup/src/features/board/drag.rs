//! Dragging a card to another column: what the drag carries, the card that follows the pointer,
//! and what the columns read of the drag in progress.

use clickup::Task;
use gpui_kit::{
    Animation, AnimationExt as _, App, AppContext as _, Context, Entity, FocusHandle, IntoElement,
    ParentElement as _, Pixels, Point, Render, Styled as _, Window, div, px, rgb,
};

use super::card::TaskCard;
use super::column::CARD_WIDTH;
use super::state::{Board, Landing};
use crate::theme::metrics::{RADIUS_CARD, lifted_shadow};
use crate::theme::motion::{CONTROL, EASE};
use crate::theme::palette::INK;
use crate::theme::typography::Typography as _;

/// What a dragged card carries: its Task and the Status it is dragged from.
pub struct DraggedTask {
    pub task_id: String,
    pub from: String,
    /// Whether that Status counts as done, which the card shows.
    pub done: bool,
}

/// What the columns of a board read of it once per render, to drag cards between them and show
/// where a card lands.
pub struct DragContext<'a> {
    pub board: &'a Entity<Board>,
    /// The Board view takes the keyboard focus as a drag starts, so that Escape cancels it.
    pub focus: &'a FocusHandle,
    /// The Task whose card is being dragged.
    pub dragged_task_id: Option<&'a str>,
    /// The Status of the column a drop would move the dragged Task to.
    pub drop_target: Option<&'a str>,
    pub landing: Option<&'a Landing>,
}

impl<'a> DragContext<'a> {
    pub fn read(board: &'a Entity<Board>, focus: &'a FocusHandle, cx: &'a App) -> Self {
        let state = board.read(cx);
        // The board keeps the last drag after it ends outside any column: only gpui knows
        // whether one is going on.
        let dragging = cx.has_active_drag();
        Self {
            board,
            focus,
            dragged_task_id: state.dragged_task_id().filter(|_| dragging),
            drop_target: state.drop_target().filter(|_| dragging),
            landing: state.landing(),
        }
    }
}

/// The card that follows the pointer during a drag. gpui draws it with its top left corner where
/// the card was, under the point the pointer grabbed, so it starts exactly over the card.
pub struct DragPreview {
    /// The dragged Task, which the board has as long as its card shows.
    task: Option<Task>,
    /// Whether the Task is at a Status that counts as done.
    done: bool,
}

impl DragPreview {
    pub fn new(task: Option<Task>, done: bool) -> Self {
        Self { task, done }
    }
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The card lifts off the board: its shadow deepens as the drag starts.
        div()
            .text_font()
            .text_color(rgb(INK))
            .w(px(CARD_WIDTH))
            .rounded(px(RADIUS_CARD))
            .children(
                self.task
                    .as_ref()
                    .map(|task| TaskCard::new(task, self.done)),
            )
            .with_animation(
                "drag-preview",
                Animation::new(CONTROL).with_easing(|progress| EASE.sample(progress)),
                |preview, lift| preview.shadow(lifted_shadow(lift)),
            )
    }
}

/// Starts the drag of a card: notes it on the board, takes the keyboard focus so that Escape
/// can cancel it, and builds the card that follows the pointer. For `on_drag`.
pub fn start_drag(
    board: Entity<Board>,
    focus: FocusHandle,
) -> impl Fn(&DraggedTask, Point<Pixels>, &mut Window, &mut App) -> Entity<DragPreview> + 'static {
    move |dragged, _, window, cx| {
        window.focus(&focus, cx);
        board.update(cx, |board, cx| {
            board.start_drag(&dragged.task_id, &dragged.from, cx);
        });
        let task = board.read(cx).task(&dragged.task_id).cloned();
        cx.new(|_| DragPreview::new(task, dragged.done))
    }
}
