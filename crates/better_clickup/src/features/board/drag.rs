//! Dragging a card to another column: what the drag carries and the card that follows the
//! pointer.

use clickup::Task;
use gpui_kit::{
    Animation, AnimationExt as _, App, AppContext as _, Context, Entity, FocusHandle, IntoElement,
    ParentElement as _, Pixels, Point, Render, Styled as _, Window, div, px, rgb,
};

use super::card::TaskCard;
use super::card_cover::Cover;
use super::column::CARD_WIDTH;
use super::state::Board;
use crate::theme::metrics::{RADIUS_CARD, lifted_shadow};
use crate::theme::motion::{CONTROL, EASE};
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// What a dragged card carries: its Task and the Status it is dragged from.
pub struct DraggedTask {
    pub task_id: String,
    pub from: String,
    /// Whether that Status counts as done, which the card shows.
    pub done: bool,
}

/// The card that follows the pointer during a drag. gpui draws it with its top left corner where
/// the card was, under the point the pointer grabbed, so it starts exactly over the card.
pub struct DragPreview {
    /// The dragged Task, which the board has as long as its card shows.
    task: Option<Task>,
    /// Whether the Task is at a Status that counts as done.
    done: bool,
    /// The cover of the card, which the card that follows the pointer keeps.
    cover: Option<Cover>,
}

impl DragPreview {
    pub fn new(task: Option<Task>, done: bool, cover: Option<Cover>) -> Self {
        Self { task, done, cover }
    }
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The card lifts off the board: its shadow deepens as the drag starts.
        div()
            .text_font()
            .text_color(rgb(colors().ink))
            .w(px(CARD_WIDTH))
            .rounded(px(RADIUS_CARD))
            .children(
                self.task
                    .as_ref()
                    .map(|task| TaskCard::new(task, self.done).cover(self.cover.clone())),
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
        let state = board.read(cx);
        let task = state.task(&dragged.task_id).cloned();
        let attachments = state.attachments();
        let cover = attachments
            .of(&dragged.task_id)
            .and_then(|read| Cover::of(read, attachments.is_fresh(&dragged.task_id)));
        cx.new(|_| DragPreview::new(task, dragged.done, cover))
    }
}
