//! A column of the Board view: one Status, its colour, name and Task count, over its cards,
//! which scroll on their own. Cards drag out of it, and drop into it to move their Task to its
//! Status.

use clickup::{Status, Task};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px, rgb,
};

use super::card::TaskCard;
use super::card_context::CardContext;
use super::card_cover::Cover;
use super::columns::ColumnCard;
use super::drag::{DraggedTask, start_drag};
use super::state::Board;
use super::task_parts::status_dot;
use crate::components::{FoldedGap, LazyBlock, fold_away};
use crate::format::status_label;
use crate::theme::metrics::{COLUMN_WIDTH, RADIUS_PANEL};
use crate::theme::motion::{ease_control, rise_in};
use crate::theme::palette::{ACCENT, COLUMN, INK, SURFACE, status_color};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The padding of the column around its header and its cards.
const PADDING: f32 = 8.;
/// The width of the accent edge of the column a dragged card would drop into.
const DROP_TARGET_EDGE: f32 = 2.;
/// The width of a card in its column, which the card under the pointer keeps.
pub const CARD_WIDTH: f32 = COLUMN_WIDTH - 2. * PADDING;

#[derive(IntoElement)]
pub struct StatusColumn {
    id: ElementId,
    status: SharedString,
    label: SharedString,
    color: Hsla,
    board: Entity<Board>,
    /// Whether a dragged card would drop into this column.
    drop_target: bool,
    /// How many Tasks are at the Status, not counting those leaving it.
    count: usize,
    /// One block per card, which builds it only while it is on screen.
    cards: Vec<LazyBlock>,
}

impl StatusColumn {
    pub fn new(status: &Status, cards: &[ColumnCard], context: &CardContext) -> Self {
        let done = status.is_done();
        Self {
            id: SharedString::from(format!("status-column-{}", status.name)).into(),
            status: status.name.clone().into(),
            label: status_label(&status.name).into(),
            color: status_color(status.color.as_deref()),
            board: context.board.clone(),
            drop_target: context.drop_target == Some(status.name.as_str()),
            count: cards.iter().filter(|card| !card.leaving).count(),
            cards: cards
                .iter()
                .enumerate()
                .map(|(place, card)| {
                    if card.leaving {
                        let cover = context.cover_of(card.task);
                        leaving_card(card.task, done, cover, gap_beside(place, cards.len()))
                    } else {
                        lazy_card(card.task, done, context)
                    }
                })
                .collect(),
        }
    }

    /// The colour dot, the name of the Status and how many Tasks are at it.
    fn header(&self) -> Div {
        let count = div()
            .flex_none()
            .px(px(8.))
            .py(px(1.))
            .rounded_full()
            .bg(rgb(SURFACE))
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(SMALL_TEXT_SIZE))
            .child(self.count.to_string());
        h_flex()
            .items_center()
            .gap(px(8.))
            .mx(px(PADDING))
            .pt(px(4.))
            .pr(px(4.))
            .pb(px(2.))
            .pl(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(INK))
            .child(status_dot(self.color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.label.clone()),
            )
            .child(count)
    }

    /// Takes the drags over the whole height of the board under the column, so that a card
    /// drops into a short column as readily as into a full one.
    fn drop_zone(&self) -> Div {
        let (board, status) = (self.board.clone(), self.status.clone());
        let (drop_board, drop_status) = (self.board.clone(), self.status.clone());
        v_flex()
            .flex_none()
            .w(px(COLUMN_WIDTH))
            .h_full()
            .on_drag_move::<DraggedTask>(move |event, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                board.update(cx, |board, cx| board.drag_over(&status, inside, cx));
            })
            .on_drop::<DraggedTask>(move |dragged, _, cx| {
                drop_board.update(cx, |board, cx| {
                    board.drop_task(&dragged.task_id, &drop_status, cx);
                });
            })
    }
}

impl RenderOnce for StatusColumn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let highlight_target = if self.drop_target { 1. } else { 0. };
        let highlight = ease_control(
            (self.id.clone(), "drop-target"),
            highlight_target,
            window,
            cx,
        );
        let zone = self.drop_zone();
        let header = self.header();
        // The cards scroll across the whole width of the column, so that neither their shadow
        // nor their lift is clipped at the edges of the scrolling area.
        let cards = div()
            .id((self.id, "cards"))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .child(
                v_flex()
                    .gap(px(PADDING))
                    .px(px(PADDING))
                    .pt(px(2.))
                    .pb(px(PADDING))
                    .children(self.cards),
            );
        let column = v_flex()
            .relative()
            .w_full()
            .max_h_full()
            .pt(px(PADDING))
            .gap(px(PADDING - 2.))
            .bg(rgb(COLUMN))
            .rounded(px(RADIUS_PANEL))
            .child(drop_target_edge(highlight))
            .child(header)
            .child(cards);
        zone.child(column)
    }
}

/// The accent edge of the column a dragged card would drop into, eased in by `highlight` from
/// 0 to 1. It lies under the content, in the padding of the column.
fn drop_target_edge(highlight: f32) -> Div {
    let accent: Hsla = rgb(ACCENT).into();
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .rounded(px(RADIUS_PANEL))
        .border(px(DROP_TARGET_EDGE))
        .border_color(accent.opacity(highlight))
}

/// The block of the card of `task`, at a Status that is `done` or not. The card is read from the
/// board and built only while the block is on screen, so a long column scrolls by building the
/// few cards in view. A card whose Attachments were never asked for asks for them as it shows.
fn lazy_card(task: &Task, done: bool, context: &CardContext) -> LazyBlock {
    let task_id = SharedString::from(task.id.clone());
    let (board, focus) = (context.board.clone(), context.focus.clone());
    LazyBlock::new(ElementId::Name(task_id.clone()), move |_, cx| {
        let context = CardContext::read(&board, &focus, cx);
        match board.read(cx).task(&task_id) {
            Some(task) if context.attachments.is_asked(&task.id) => card(task, done, &context),
            Some(task) => div()
                .child(card(task, done, &context))
                .child(attachments_request(board.clone(), task.id.clone()))
                .into_any_element(),
            None => div().into_any_element(),
        }
    })
}

/// The block of the card of `task`, which has just left the board from a Status that is `done`
/// or not: it fades out and folds its place away, with the gap `gap` beside it, under the
/// `cover` it had. It no longer opens or drags.
fn leaving_card(task: &Task, done: bool, cover: Option<Cover>, gap: FoldedGap) -> LazyBlock {
    let task = task.clone();
    LazyBlock::new(ElementId::Name(task.id.clone().into()), move |_, _| {
        let card = v_flex().child(TaskCard::new(&task, done).cover(cover));
        fold_away(card, "leaving", gap).into_any_element()
    })
}

/// The gap of the column beside its card at `place` among `count`: the one after it, or the
/// one before the last card.
fn gap_beside(place: usize, count: usize) -> FoldedGap {
    if place + 1 < count {
        FoldedGap::After(px(PADDING))
    } else if place > 0 {
        FoldedGap::Before(px(PADDING))
    } else {
        FoldedGap::None
    }
}

/// The card of `task`, at a Status that is `done` or not, which opens the Task in the drawer and
/// drags to other columns. A card that has just landed rises in.
fn card(task: &Task, done: bool, context: &CardContext) -> AnyElement {
    let card = TaskCard::new(task, done)
        .cover(context.cover_of(task))
        .dragged(context.dragged_task_id == Some(task.id.as_str()))
        .selected(context.selected_task_id == Some(task.id.as_str()))
        .on_click(open_task(
            context.board.clone(),
            context.focus.clone(),
            task.id.clone(),
        ))
        .on_drag(
            DraggedTask {
                task_id: task.id.clone(),
                from: task.status.clone(),
                done,
            },
            start_drag(context.board.clone(), context.focus.clone()),
        );
    match context
        .landings
        .iter()
        .find(|landing| landing.task_id == task.id)
    {
        Some(landing) => {
            rise_in(v_flex().child(card), ("landing", landing.number)).into_any_element()
        }
        None => card.into_any_element(),
    }
}

/// Asks the board for the Attachments of the Task `task_id` once its card is drawn on screen:
/// an element of no size, which only a block on screen gets to prepaint. ClickUp gives the
/// Attachments one Task at a time, so the cards that never show never ask.
pub(super) fn attachments_request(board: Entity<Board>, task_id: String) -> impl IntoElement {
    canvas(
        move |_, _, cx| {
            // Deferred: the board is not changed while its column draws.
            cx.defer(move |cx| {
                board.update(cx, |board, cx| board.show_attachments(&task_id, cx));
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}

/// Opens the Task `task_id` in the drawer, and takes the keyboard focus so that Escape closes
/// it. For `on_click`: a card that is dragged is not clicked.
fn open_task(
    board: Entity<Board>,
    focus: FocusHandle,
    task_id: String,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        window.focus(&focus, cx);
        board.update(cx, |board, cx| board.select_task(&task_id, cx));
    }
}
