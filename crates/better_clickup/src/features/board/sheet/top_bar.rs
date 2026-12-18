//! The bar at the top of the sheet: the id of the Task and its List, where it stands among the
//! Tasks of the board with the arrows that step through them, and the button that closes the
//! sheet.

use clickup::Task;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, Div, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::components::{CloseButton, HoverSurface};
use crate::features::board::state::{Board, Step, TaskPlace};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

const BUTTON_SIDE: f32 = 36.;
const ICON_SIZE: f32 = 16.;
const ID_RADIUS: f32 = 8.;
const DIVIDER_HEIGHT: f32 = 20.;

#[derive(IntoElement)]
pub(super) struct TopBar {
    id: SharedString,
    list_name: SharedString,
    place: Option<TaskPlace>,
    board: Entity<Board>,
}

impl TopBar {
    /// The bar of the sheet of `task`, which stands at `place` on `board`.
    pub(super) fn new(
        task: &Task,
        board: &Entity<Board>,
        place: Option<TaskPlace>,
        cx: &App,
    ) -> Self {
        Self {
            id: task.custom_id.as_ref().unwrap_or(&task.id).clone().into(),
            list_name: board.read(cx).list().name.clone().into(),
            place,
            board: board.clone(),
        }
    }
}

impl RenderOnce for TopBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // The arrows are of no use without another Task to step to: one the Filter keeps, other
        // than the Task shown when the Filter keeps it.
        let stepping = self
            .place
            .filter(|place| place.count > usize::from(place.number.is_some()));
        let board = self.board.clone();
        let close = CloseButton::new("task-sheet-close", px(BUTTON_SIDE), px(ICON_SIZE))
            .on_click(move |_, _, cx| board.update(cx, |board, cx| board.close_task(cx)));
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .pt(px(14.))
            .pr(px(14.))
            .pl(px(24.))
            .child(id_chip(self.id))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(colors().muted))
                    .child(format!("in {}", self.list_name)),
            )
            .child(div().flex_1())
            .children(stepping.map(|place| {
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .children(place.number.map(|number| position(number, place.count)))
                    .child(step_button(&self.board, Step::Previous))
                    .child(step_button(&self.board, Step::Next))
                    .child(divider())
            }))
            .child(close)
    }
}

/// The id of the Task in a neutral chip.
fn id_chip(id: SharedString) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(ID_RADIUS))
        .bg(rgb(colors().background))
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TEXT_SIZE))
        .child(id)
}

/// "3 of 9".
fn position(number: usize, count: usize) -> Div {
    div()
        .flex_none()
        .mr(px(2.))
        .data_font()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(format!("{number} of {count}"))
}

/// The arrow that opens the Task one `step` away on the board.
fn step_button(board: &Entity<Board>, step: Step) -> HoverSurface {
    let (id, icon) = match step {
        Step::Previous => ("task-sheet-previous", IconName::ChevronLeft),
        Step::Next => ("task-sheet-next", IconName::ChevronRight),
    };
    let board = board.clone();
    HoverSurface::new(id, px(RADIUS_CONTROL))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(BUTTON_SIDE))
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.step_selected_task(step, cx));
        })
        .child(Icon::new(icon).size(px(ICON_SIZE)))
}

/// The thin line between the arrows and the close button.
fn divider() -> Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(DIVIDER_HEIGHT))
        .mx(px(2.))
        .bg(rgb(colors().border))
}
