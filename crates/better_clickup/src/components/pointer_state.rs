//! Whether the pointer is over an element and holds it pressed, kept across renders so that a
//! transition can ease towards it: gpui's own hover and active styles switch at once.

use gpui_kit::{
    App, Div, ElementId, Entity, Hsla, InteractiveElement as _, MouseButton, Stateful,
    StatefulInteractiveElement as _, Window,
};

use crate::theme::motion::ease_control;

pub struct PointerState {
    hovered: Entity<bool>,
    pressed: Entity<bool>,
}

impl PointerState {
    /// The pointer state of the element `id`, kept for as long as it renders.
    pub fn track(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        Self {
            hovered: window.use_keyed_state((id.clone(), "hovered"), cx, |_, _| false),
            pressed: window.use_keyed_state((id.clone(), "pressed"), cx, |_, _| false),
        }
    }

    pub fn hovered(&self, cx: &App) -> bool {
        *self.hovered.read(cx)
    }

    pub fn pressed(&self, cx: &App) -> bool {
        *self.pressed.read(cx)
    }

    /// The edge of the element `id`, easing from `resting` to `hovered` as the pointer comes
    /// over it.
    pub fn eased_edge(
        &self,
        id: &ElementId,
        resting: Hsla,
        hovered: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) -> Hsla {
        let target = if self.hovered(cx) { hovered } else { resting };
        ease_control((id.clone(), "edge"), target, window, cx)
    }

    /// The fill of the element `id`, easing from `resting` to `pressed` as the pointer holds it
    /// pressed.
    pub fn eased_fill(
        &self,
        id: &ElementId,
        resting: Hsla,
        pressed: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) -> Hsla {
        let target = if self.pressed(cx) { pressed } else { resting };
        ease_control((id.clone(), "fill"), target, window, cx)
    }

    /// Keeps this state in step with the pointer over `element`. A press ends wherever the
    /// button is released.
    pub fn attach(&self, element: Stateful<Div>) -> Stateful<Div> {
        let (hovered, pressed) = (self.hovered.clone(), self.pressed.clone());
        let (pressed_up, pressed_out) = (pressed.clone(), pressed.clone());
        element
            .on_hover(move |now, _, cx| set(&hovered, *now, cx))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| set(&pressed, true, cx))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                set(&pressed_up, false, cx)
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                set(&pressed_out, false, cx)
            })
    }
}

/// Renders again only when the flag changes.
fn set(flag: &Entity<bool>, value: bool, cx: &mut App) {
    flag.update(cx, |flag, cx| {
        if *flag != value {
            *flag = value;
            cx.notify();
        }
    });
}
