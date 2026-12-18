//! The switch of a setting that is on or off: a pill track that fills with the accent as it turns
//! on, and a round knob that slides to the side it stands on. Both ease as the switch changes, and
//! the empty track darkens under the pointer.

use gpui_kit::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::PointerState;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const TRACK_WIDTH: f32 = 36.;
const TRACK_HEIGHT: f32 = 20.;
/// How far the knob lies inside the edge of the track.
const KNOB_INSET: f32 = 2.;
const KNOB_SIDE: f32 = TRACK_HEIGHT - 2. * KNOB_INSET;
/// How far the knob travels from one side to the other.
const KNOB_TRAVEL: f32 = TRACK_WIDTH - KNOB_SIDE - 2. * KNOB_INSET;

type ToggleHandler = Box<dyn Fn(bool, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ToggleSwitch {
    id: ElementId,
    on: bool,
    on_toggle: Option<ToggleHandler>,
}

impl ToggleSwitch {
    /// A switch standing `on` or off.
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            on_toggle: None,
        }
    }

    /// Called with the state a click asks for: the other one.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ToggleSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let track_target: Hsla = rgb(if pointer.hovered(cx) {
            colors().muted
        } else {
            colors().border_strong
        })
        .into();
        let track = ease_control((self.id.clone(), "track"), track_target, window, cx);
        let on = ease_control(
            (self.id.clone(), "on"),
            f32::from(u8::from(self.on)),
            window,
            cx,
        );
        let accent: Hsla = rgb(colors().accent).into();
        let fill = div()
            .absolute()
            .inset_0()
            .rounded_full()
            .bg(accent.opacity(on));
        let knob = div()
            .absolute()
            .top(px(KNOB_INSET))
            .left(px(KNOB_INSET + KNOB_TRAVEL * on))
            .size(px(KNOB_SIDE))
            .rounded_full()
            .bg(rgb(colors().on_accent));
        let switch = pointer
            .attach(div().id(self.id))
            .relative()
            .flex_none()
            .w(px(TRACK_WIDTH))
            .h(px(TRACK_HEIGHT))
            .rounded_full()
            .cursor_pointer()
            .bg(track)
            .child(fill)
            .child(knob);
        match self.on_toggle {
            Some(handler) => {
                let next = !self.on;
                switch.on_click(move |_, window, cx| handler(next, window, cx))
            }
            None => switch,
        }
    }
}
