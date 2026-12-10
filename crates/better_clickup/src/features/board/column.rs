//! A column of the Board view: one Status, its colour, name and Task count, over its cards,
//! which scroll on their own. Cards drag out of it, and drop into it to move their Task to its
//! Status.

use clickup::{Status, Task};
use gpui_kit::base::transition;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::card::TaskCard;
use super::drag::{DragContext, DraggedTask, start_drag};
use super::state::Board;
use crate::format::status_label;
use crate::theme::metrics::{COLUMN_WIDTH, RADIUS_PANEL};
use crate::theme::motion::{self, CONTROL, rise_in};
use crate::theme::palette::{ACCENT, COLUMN, INK, STATUS_FALLBACK, SURFACE};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The padding of the column around its header and its cards.
const PADDING: f32 = 8.;
const DOT_SIDE: f32 = 8.;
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
    cards: Vec<AnyElement>,
}

impl StatusColumn {
    pub fn new(status: &Status, tasks: &[&Task], drag: &DragContext) -> Self {
        let color = status
            .color
            .as_deref()
            .and_then(|color| Rgba::try_from(color).ok())
            .unwrap_or_else(|| rgb(STATUS_FALLBACK));
        Self {
            id: SharedString::from(format!("status-column-{}", status.name)).into(),
            status: status.name.clone().into(),
            label: status_label(&status.name).into(),
            color: color.into(),
            board: drag.board.clone(),
            drop_target: drag.drop_target == Some(status.name.as_str()),
            cards: tasks
                .iter()
                .map(|task| card(task, status.is_done(), drag))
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
            .child(self.cards.len().to_string());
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
            .child(
                div()
                    .flex_none()
                    .size(px(DOT_SIDE))
                    .rounded_full()
                    .bg(self.color),
            )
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
        let highlight = transition(
            (self.id.clone(), "drop-target"),
            highlight_target,
            motion::eased(CONTROL),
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

/// The card of `task`, at a Status that is `done` or not, which drags to other columns. A card
/// that has just landed rises in.
fn card(task: &Task, done: bool, drag: &DragContext) -> AnyElement {
    let card = TaskCard::new(task, done)
        .dragged(drag.dragged_task_id == Some(task.id.as_str()))
        .on_drag(
            DraggedTask {
                task_id: task.id.clone(),
                from: task.status.clone(),
                done,
            },
            start_drag(drag.board.clone(), drag.focus.clone()),
        );
    match drag.landing.filter(|landing| landing.task_id == task.id) {
        Some(landing) => {
            rise_in(v_flex().child(card), ("landing", landing.number)).into_any_element()
        }
        None => card.into_any_element(),
    }
}
