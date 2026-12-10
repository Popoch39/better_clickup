//! A card of the Board view: one Task, in the Spatial card style. It lifts under the pointer
//! and settles back under a press.

use clickup::Task;
use gpui_kit::base::transition;
use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Div, ElementId, FontWeight, Hsla, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Stateful, StatefulInteractiveElement,
    Styled as _, Window, div, px, relative, rgb,
};

use crate::components::PointerState;
use crate::theme::metrics::{RADIUS_CARD, resting_shadow};
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::{BORDER, BORDER_STRONG, INK, SURFACE};

/// How far the card rises under the pointer, in logical pixels.
const LIFT: f32 = 2.;
/// How visible the card stays while it is dragged away, keeping its place in the column.
const DRAGGED_OPACITY: f32 = 0.4;
const NAME_SIZE: f32 = 14.;
const NAME_LINE_HEIGHT: f32 = 1.35;

/// Handlers attach to the card itself, as to a `div` with an id.
#[derive(IntoElement)]
pub struct TaskCard {
    id: ElementId,
    base: Stateful<Div>,
    name: SharedString,
    dragged: bool,
}

impl TaskCard {
    pub fn new(task: &Task) -> Self {
        let id = ElementId::from(SharedString::from(format!("task-card-{}", task.id)));
        Self {
            base: div().id(id.clone()),
            id,
            name: task.name.clone().into(),
            dragged: false,
        }
    }

    /// Dims the card while it is dragged to another column.
    pub fn dragged(mut self, dragged: bool) -> Self {
        self.dragged = dragged;
        self
    }

    /// What the card says about its Task.
    fn content(&self) -> Div {
        v_flex().gap(px(10.)).child(
            div()
                .text_size(px(NAME_SIZE))
                .line_height(relative(NAME_LINE_HEIGHT))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(INK))
                .child(self.name.clone()),
        )
    }
}

impl InteractiveElement for TaskCard {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for TaskCard {}

impl RenderOnce for TaskCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let raised = pointer.hovered(cx) && !pointer.pressed(cx);
        let eased = || motion::eased(CONTROL);
        let lift_target = if raised { 1. } else { 0. };
        let lift = transition((self.id.clone(), "lift"), lift_target, eased(), window, cx);
        let border_target: Hsla = if pointer.hovered(cx) {
            rgb(BORDER_STRONG).into()
        } else {
            rgb(BORDER).into()
        };
        let border = transition(
            (self.id.clone(), "border"),
            border_target,
            eased(),
            window,
            cx,
        );

        let opacity_target = if self.dragged { DRAGGED_OPACITY } else { 1. };
        let opacity = transition(
            (self.id.clone(), "opacity"),
            opacity_target,
            eased(),
            window,
            cx,
        );

        let content = self.content();
        pointer
            .attach(self.base)
            .relative()
            .top(px(-LIFT * lift))
            .flex_none()
            .py(px(12.))
            .px(px(14.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(border)
            .rounded(px(RADIUS_CARD))
            .shadow(resting_shadow())
            .opacity(opacity)
            .child(content)
    }
}
