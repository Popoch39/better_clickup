//! A Spatial text field around a gpui-kit input: a soft grey well whose edge darkens under the
//! pointer and which turns white, with an accent edge and glow, while it takes typing. Each
//! change eases.

use gpui_kit::base::transition;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, BoxShadow, ElementId, Entity, Focusable as _, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use super::PointerState;
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::{ACCENT, BACKGROUND, BORDER, BORDER_STRONG, SURFACE};
use crate::theme::typography::TEXT_SIZE;

const HEIGHT: f32 = 40.;
/// The accent glow around a focused field: this wide, this strong at full focus.
const GLOW_WIDTH: f32 = 3.;
const GLOW_OPACITY: f32 = 0.15;
/// How faded a disabled field is.
const DISABLED_OPACITY: f32 = 0.5;

/// Fills the width it is given.
#[derive(IntoElement)]
pub struct TextField {
    id: ElementId,
    state: Entity<InputState>,
    disabled: bool,
}

impl TextField {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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
    fn target(focused: bool, hovered: bool) -> Self {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        match (focused, hovered) {
            (true, _) => Self {
                fill: color(SURFACE),
                edge: color(ACCENT),
                glow: 1.,
            },
            (false, true) => Self {
                fill: color(BACKGROUND),
                edge: color(BORDER_STRONG),
                glow: 0.,
            },
            (false, false) => Self {
                fill: color(BACKGROUND),
                edge: color(BORDER),
                glow: 0.,
            },
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let pointer = PointerState::track(&id, window, cx);
        let focused = !self.disabled && self.state.read(cx).focus_handle(cx).is_focused(window);
        let hovered = !self.disabled && pointer.hovered(cx);
        let target = Frame::target(focused, hovered);

        let eased = || motion::eased(CONTROL);
        let fill = transition((id.clone(), "fill"), target.fill, eased(), window, cx);
        let edge = transition((id.clone(), "edge"), target.edge, eased(), window, cx);
        let glow = transition((id.clone(), "glow"), target.glow, eased(), window, cx);

        let input = Input::new(&self.state)
            .appearance(false)
            .disabled(self.disabled)
            .text_size(px(TEXT_SIZE));
        pointer
            .attach(div().id(id))
            .flex()
            .items_center()
            .w_full()
            .h(px(HEIGHT))
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .when(glow > 0., |field| field.shadow(focus_glow(glow)))
            .when(self.disabled, |field| field.opacity(DISABLED_OPACITY))
            .child(input)
    }
}

/// The accent glow of a focused field, `strength` of the way in.
fn focus_glow(strength: f32) -> Vec<BoxShadow> {
    let accent: Hsla = rgb(ACCENT).into();
    vec![
        BoxShadow::new(px(0.), px(0.), accent.opacity(GLOW_OPACITY * strength))
            .spread_radius(px(GLOW_WIDTH)),
    ]
}
