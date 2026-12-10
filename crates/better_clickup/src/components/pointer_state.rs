//! Whether the pointer is over an element and holds it pressed, kept across renders so that a
//! transition can ease towards it: gpui's own hover and active styles switch at once.

use gpui_kit::{
    App, Div, ElementId, Entity, InteractiveElement as _, MouseButton, Stateful,
    StatefulInteractiveElement as _, Window,
};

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
