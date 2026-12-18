//! A column of the Board view: one Status, its colour, name and Task count, over its cards,
//! which scroll on their own. Cards drag out of it, and drop into it to move their Task to its
//! Status. Only the cards on screen are built, whatever the length of the column.

use std::rc::Rc;

use clickup::{Status, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ListSizingBehavior, ListState, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    list, px, rgb,
};

use super::card::TaskCard;
use super::card_actions::CardActionsTarget;
use super::card_context::CardContext;
use super::card_field::CardField;
use super::card_subtasks::OpenSubtask;
use super::columns::CardSlot;
use super::drag::{DraggedTask, start_drag};
use super::filter_motion::{Moving, Presence};
use super::new_task_field::{NewTaskField, open_new_task_field};
use super::state::Board;
use super::task_count::TaskCount;
use super::task_detail::EditTarget;
use crate::components::{Collapse, HoverSurface, fold_away, status_dot};
use crate::format::status_label;
use crate::theme::metrics::{COLUMN_WIDTH, RADIUS_PANEL, RADIUS_SMALL};
use crate::theme::motion::{ease_control, rise_in};
use crate::theme::palette::{colors, column_tint, status_color};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The padding of the column around its header and its cards.
const PADDING: f32 = 8.;
/// The width of the accent edge of the column a dragged card would drop into.
const DROP_TARGET_EDGE: f32 = 2.;
/// The square button in the header that opens the field for a new Task, and its plus.
const ADD_SIDE: f32 = 28.;
const ADD_ICON_SIZE: f32 = 15.;
/// The width of a card in its column, which the card under the pointer keeps.
pub const CARD_WIDTH: f32 = COLUMN_WIDTH - 2. * PADDING;

/// The cards of a column, as its view keeps them between two changes of the board.
pub struct ColumnCards {
    pub slots: Rc<[CardSlot]>,
    /// How many Tasks at the Status the Filter keeps, out of all, not counting those leaving it.
    pub count: TaskCount,
    /// The cards the Filter moves in or out.
    pub moving: Moving,
    /// The scroll of the cards, and the height measured for each.
    pub list: ListState,
}

#[derive(IntoElement)]
pub struct StatusColumn {
    id: ElementId,
    status: SharedString,
    label: SharedString,
    color: Hsla,
    /// Whether the Status counts as done, which the cards show.
    done: bool,
    board: Entity<Board>,
    focus: FocusHandle,
    /// Whether a dragged card would drop into this column.
    drop_target: bool,
    cards: ColumnCards,
    /// The field for a new Task, which the header opens at this Status.
    new_task: Entity<NewTaskField>,
    /// Whether the field for a new Task is open at this Status, at the end of the column.
    drafting: bool,
    /// The field a card of the column opens to rename its Task or to name a new Subtask.
    card_field: Entity<CardField>,
}

impl StatusColumn {
    pub fn new(
        status: &Status,
        cards: ColumnCards,
        context: &CardContext,
        new_task: &Entity<NewTaskField>,
        card_field: &Entity<CardField>,
    ) -> Self {
        Self {
            id: SharedString::from(format!("status-column-{}", status.name)).into(),
            status: status.name.clone().into(),
            label: status_label(&status.name).into(),
            color: status_color(status.color.as_deref()),
            done: status.is_done(),
            board: context.board.clone(),
            focus: context.focus.clone(),
            drop_target: context.drop_target == Some(status.name.as_str()),
            cards,
            new_task: new_task.clone(),
            drafting: context.draft_status == Some(status.name.as_str()),
            card_field: card_field.clone(),
        }
    }

    /// The colour dot, the name of the Status, how many Tasks are at it, and the button that
    /// adds a Task to it.
    fn header(&self) -> Div {
        let count = div()
            .flex_none()
            .px(px(8.))
            .py(px(1.))
            .rounded_full()
            .bg(rgb(colors().surface))
            .data_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(SMALL_TEXT_SIZE))
            .child(self.cards.count);
        h_flex()
            .items_center()
            .gap(px(8.))
            .mx(px(PADDING))
            .pt(px(4.))
            .pr(px(4.))
            .pb(px(2.))
            .pl(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(colors().ink))
            .child(status_dot(self.color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.label.clone()),
            )
            .child(count)
            .child(add_button(&self.id, &self.status, &self.new_task))
    }

    /// Takes the drags over the whole height of the board under the column, so that a card
    /// drops into a short column as readily as into a full one.
    fn drop_zone(&self) -> Div {
        let (board, status) = (self.board.clone(), self.status.clone());
        let (drop_board, drop_status) = (self.board.clone(), self.status.clone());
        v_flex()
            .debug_selector(|| column_selector(&self.status))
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

    /// The cards, scrolling across the whole width of the column, so that neither their shadow
    /// nor their lift is clipped at the edges of the scrolling area. The list builds the cards
    /// on screen only, and is as high as its cards until the column reaches the bottom of the
    /// board. Inferring that height lays the cards on screen out twice a frame, so once they
    /// overflow the column (`fills`), the list fills the room left instead, which is the height
    /// it would infer.
    fn cards(self, fills: bool) -> impl IntoElement {
        let ColumnCards {
            slots,
            moving,
            list: state,
            ..
        } = self.cards;
        let (board, focus, done, field) = (self.board, self.focus, self.done, self.card_field);
        list(state, move |index, _, cx| match slots.get(index) {
            Some(slot) => {
                let now = cx.background_executor().now();
                let presence = moving.presence(slot.task_id(), now);
                card_item(slot, done, presence, &board, &focus, &field, cx)
            }
            None => div().into_any_element(),
        })
        .with_sizing_behavior(if fills {
            ListSizingBehavior::Auto
        } else {
            ListSizingBehavior::Infer
        })
        .flex_1()
        .min_h_0()
        .px(px(PADDING))
        .pt(px(2.))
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
        let fills = overflows(&self.cards.list);
        let column = v_flex()
            .relative()
            .w_full()
            .max_h_full()
            .when(fills, |column| column.h_full())
            .pt(px(PADDING))
            .gap(px(PADDING - 2.))
            .bg(column_tint(self.color))
            .rounded(px(RADIUS_PANEL))
            .child(drop_target_edge(highlight))
            .child(header);
        let draft = self.drafting.then(|| self.new_task.clone());
        let column = column
            .child(self.cards(fills))
            .when_some(draft, |column, field| {
                column.child(
                    div()
                        .flex_none()
                        .px(px(PADDING))
                        .pb(px(PADDING))
                        .child(field),
                )
            });
        zone.child(column)
    }
}

/// Whether the cards of `list`, as it was last drawn, were higher than the room it had.
fn overflows(list: &ListState) -> bool {
    list.viewport_bounds().size.height > px(0.) && list.max_offset_for_scrollbar().y > px(0.)
}

/// What tests name the column of the Status `status` by, its whole height.
fn column_selector(status: &str) -> String {
    format!("board-column-{status}")
}

/// What tests name the card of the Task `task_id` by.
fn card_selector(task_id: &str) -> String {
    format!("board-card-{task_id}")
}

/// The plus in the header of the column `column`, which opens the field for a new Task at its
/// Status `status`.
fn add_button(
    column: &ElementId,
    status: &SharedString,
    new_task: &Entity<NewTaskField>,
) -> impl IntoElement {
    let (status, new_task) = (status.clone(), new_task.clone());
    HoverSurface::new((column.clone(), "add-task"), px(RADIUS_SMALL))
        .foreground(rgb(colors().text_strong))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(ADD_SIDE))
        .on_click(move |_, window, cx| {
            open_new_task_field(&new_task, &status, window, cx);
        })
        .child(Icon::new(IconName::Plus).size(px(ADD_ICON_SIZE)))
}

/// The accent edge of the column a dragged card would drop into, eased in by `highlight` from
/// 0 to 1. It lies under the content, in the padding of the column.
fn drop_target_edge(highlight: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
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

/// One card of the list in its place: as wide as a card, whatever the list measures it in, with
/// the gap of the column under it, which folds away with a card that leaves. A card the Filter
/// moves shows as its `presence` says.
fn card_item(
    slot: &CardSlot,
    done: bool,
    presence: Option<Presence>,
    board: &Entity<Board>,
    focus: &FocusHandle,
    field: &Entity<CardField>,
    cx: &App,
) -> AnyElement {
    let item = div()
        .id(ElementId::from(slot.task_id().to_owned()))
        .debug_selector(|| card_selector(slot.task_id()))
        .w(px(CARD_WIDTH));
    let context = CardContext::read(board, focus, cx);
    let card = match slot {
        CardSlot::Shown { task_id, place } => match board.read(cx).task_at(*place, task_id) {
            Some(task) => shown_card(task, done, &context, field).into_any_element(),
            None => return item.into_any_element(),
        },
        CardSlot::Leaving(task) => {
            let card = leaving_card(task, done, &context);
            match presence {
                Some(_) => card.into_any_element(),
                // Its Task left the board: it fades out as everything that leaves a list does.
                None => fold_away(card, "leaving").into_any_element(),
            }
        }
    };
    match presence {
        Some(presence) => item.child(moved_by_filter(card, presence)),
        None => item.child(card),
    }
    .into_any_element()
}

/// `card` as the Filter moves it at this frame: faded and its place folded as `presence` says.
/// The same element whether its Task is kept or left out, so that a card turned back keeps the
/// height it measured.
fn moved_by_filter(card: AnyElement, presence: Presence) -> Collapse {
    Collapse::new("filter-motion", div().opacity(presence.opacity).child(card))
        .folded(presence.folded)
}

/// The card of `task`, at a Status that is `done` or not, over its gap, which opens `field`.
/// A card whose Attachments were never asked for asks for them as it shows.
fn shown_card(task: &Task, done: bool, context: &CardContext, field: &Entity<CardField>) -> Div {
    let shown = v_flex()
        .relative()
        .pb(px(PADDING))
        .child(card(task, done, context, field));
    if context.attachments.is_asked(&task.id) {
        shown
    } else {
        shown.child(attachments_request(context.board.clone(), task.id.clone()))
    }
}

/// The card of `task`, which has just left the board, or the Filter, from a Status that is
/// `done` or not, over its gap, under the cover it had. It no longer opens or drags.
fn leaving_card(task: &Task, done: bool, context: &CardContext) -> Div {
    v_flex()
        .pb(px(PADDING))
        .child(TaskCard::new(task, done).cover(context.cover_of(task)))
}

/// The card of `task`, at a Status that is `done` or not, which opens the Task in the drawer,
/// drags to other columns, and offers its quick actions, which open `field`. A card that has
/// just landed rises in.
fn card(task: &Task, done: bool, context: &CardContext, field: &Entity<CardField>) -> AnyElement {
    let open_subtask: OpenSubtask =
        Rc::new(open_subtask(context.board.clone(), context.focus.clone()));
    let card = TaskCard::new(task, done)
        .cover(context.cover_of(task))
        .assignee_menu(context.board)
        .field_menus(context.board)
        .open_subtasks(&open_subtask, context.selected_task_id)
        .priority_menu(EditTarget::task(context.board, &task.id))
        .quick_actions(CardActionsTarget {
            board: context.board.clone(),
            field: field.clone(),
        })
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
pub(in crate::features::board) fn attachments_request(
    board: Entity<Board>,
    task_id: String,
) -> impl IntoElement {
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

/// Opens a Subtask, by its id, in the drawer, as a card opens its Task.
fn open_subtask(
    board: Entity<Board>,
    focus: FocusHandle,
) -> impl Fn(&str, &mut Window, &mut App) + 'static {
    move |task_id, window, cx| {
        window.focus(&focus, cx);
        board.update(cx, |board, cx| board.select_task(task_id, cx));
    }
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
