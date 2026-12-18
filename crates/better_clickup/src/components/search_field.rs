//! The field that searches the Tasks of a List by name, in the toolbar of its views: a grey
//! well, white with an accent ring while it takes typing. Each change eases.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, Entity, Focusable as _, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Window, px, rgb,
};

use super::outer_ring;
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::TEXT_SIZE;

const WIDTH: f32 = 240.;
const HEIGHT: f32 = 32.;
const ICON_SIZE: f32 = 15.;
/// The accent ring around the field while it takes typing.
const FOCUS_RING: f32 = 2.;

#[derive(IntoElement)]
pub struct SearchField {
    /// Tells the field from the other one of the window, keys its easing, and names it for tests.
    id: &'static str,
    state: Entity<InputState>,
}

impl SearchField {
    pub fn new(id: &'static str, state: &Entity<InputState>) -> Self {
        Self {
            id,
            state: state.clone(),
        }
    }
}

impl RenderOnce for SearchField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window);
        let fill_target: Hsla = rgb(if focused {
            colors().surface
        } else {
            colors().background
        })
        .into();
        let fill = ease_control((id, "fill"), fill_target, window, cx);
        let ring = ease_control((id, "ring"), if focused { 1. } else { 0. }, window, cx);
        let input = Input::new(&self.state)
            .appearance(false)
            .p_0()
            .flex_1()
            .text_size(px(TEXT_SIZE));
        h_flex()
            .id(id)
            .debug_selector(move || id.to_owned())
            .flex_none()
            .items_center()
            .gap(px(8.))
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .px(px(12.))
            .relative()
            .rounded(px(RADIUS_CONTROL))
            .bg(fill)
            .text_color(rgb(colors().muted))
            .child(Icon::new(IconName::Search).size(px(ICON_SIZE)))
            .child(input)
            .when(ring > 0., |field| field.child(focus_ring(ring)))
    }
}

/// The accent ring of the focused field, `strength` of the way in.
fn focus_ring(strength: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    outer_ring(accent.opacity(strength), FOCUS_RING, RADIUS_CONTROL, 0.)
}
