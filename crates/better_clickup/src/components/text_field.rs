//! A Spatial text field around a gpui-kit input: a soft grey well whose edge darkens under the
//! pointer and which turns white, with an accent edge and glow, while it takes typing. Each
//! change eases.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, Entity, Focusable as _, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use super::{PointerState, outer_ring};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::TEXT_SIZE;

const HEIGHT: f32 = 40.;
/// The accent glow around a focused field: this wide, this strong at full focus.
const GLOW_WIDTH: f32 = 3.;
const GLOW_OPACITY: f32 = 0.15;

/// Fills the width it is given.
#[derive(IntoElement)]
pub struct TextField {
    id: ElementId,
    state: Entity<InputState>,
    invalid: bool,
}

impl TextField {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            invalid: false,
        }
    }

    /// Edges the field in the colour of a refused value, until it is focused again.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

/// What the field eases towards.
struct Frame {
    fill: Hsla,
    edge: Hsla,
    glow: f32,
}

impl Frame {
    fn target(focused: bool, hovered: bool, invalid: bool) -> Self {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        if invalid && !focused {
            return Self {
                fill: color(colors().surface),
                edge: color(colors().invalid),
                glow: 0.,
            };
        }
        match (focused, hovered) {
            (true, _) => Self {
                fill: color(colors().surface),
                edge: color(colors().accent),
                glow: 1.,
            },
            (false, true) => Self {
                fill: color(colors().background),
                edge: color(colors().border_strong),
                glow: 0.,
            },
            (false, false) => Self {
                fill: color(colors().background),
                edge: color(colors().border),
                glow: 0.,
            },
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let pointer = PointerState::track(&id, window, cx);
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let hovered = pointer.hovered(cx);
        let target = Frame::target(focused, hovered, self.invalid);
        let fill = ease_control((id.clone(), "fill"), target.fill, window, cx);
        let edge = ease_control((id.clone(), "edge"), target.edge, window, cx);
        let glow = ease_control((id.clone(), "glow"), target.glow, window, cx);

        let input = Input::new(&self.state)
            .appearance(false)
            .text_size(px(TEXT_SIZE));
        pointer
            .attach(div().id(id))
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(HEIGHT))
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .child(input)
            .when(glow > 0., |field| {
                field.child(focus_glow(glow, RADIUS_CONTROL))
            })
    }
}

/// The accent glow of a focused field edged by a one-pixel border and rounded at `radius`,
/// `strength` of the way in. A child of the field, which is `relative`.
pub fn focus_glow(strength: f32, radius: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    outer_ring(
        accent.opacity(GLOW_OPACITY * strength),
        GLOW_WIDTH,
        radius,
        1.,
    )
}
