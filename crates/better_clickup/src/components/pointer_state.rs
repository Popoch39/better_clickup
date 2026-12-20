//! Whether the pointer is over an element and holds it pressed, kept across renders so that a
//! transition can ease towards it: gpui's own hover and active styles switch at once. The values
//! the element eases are kept with it, under the one key of the element: gpui looks a key up on
//! every frame that draws the element, at rest or not, so a key per value would cost each row
//! and each card several lookups a frame.

use std::any::Any;
use std::cell::RefCell;

use gpui_kit::base::{Interpolate, Transition, TransitionState};
use gpui_kit::{
    App, Div, ElementId, Entity, Hsla, InteractiveElement as _, MouseButton, Stateful,
    StatefulInteractiveElement as _, Window,
};

use crate::theme::motion::{CONTROL, eased};

pub struct PointerState {
    tracked: Entity<Tracked>,
}

/// What an element keeps across renders.
#[derive(Default)]
struct Tracked {
    hovered: bool,
    pressed: bool,
    /// The values the element eases, by their name. They move on as the element renders, where
    /// the state is only read.
    eased: RefCell<Vec<(&'static str, Box<dyn Any>)>>,
}

impl Tracked {
    /// The transition of the value `name`, which starts at rest the first time it is asked for.
    fn eased<T: Interpolate + 'static>(&self, name: &'static str) -> TransitionState<T> {
        let mut eased = self.eased.borrow_mut();
        let kept = eased
            .iter()
            .filter(|(kept, _)| *kept == name)
            .find_map(|(_, state)| state.downcast_ref::<TransitionState<T>>());
        if let Some(state) = kept {
            return state.clone();
        }
        let state = TransitionState::<T>::default();
        eased.push((name, Box::new(state.clone())));
        state
    }
}

impl PointerState {
    /// The pointer state of the element `id`, kept for as long as it renders.
    pub fn track(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        Self {
            tracked: window.use_keyed_state((id.clone(), "pointer"), cx, |_, _| Tracked::default()),
        }
    }

    pub fn hovered(&self, cx: &App) -> bool {
        self.tracked.read(cx).hovered
    }

    pub fn pressed(&self, cx: &App) -> bool {
        self.tracked.read(cx).pressed
    }

    /// Eases the value `name` of the element, such as its fill or its lift, towards `target`
    /// as the pointer or the keyboard changes it, over [`CONTROL`] on the design's curve. A name
    /// tells one value of the element from the others.
    pub fn ease<T>(&self, name: &'static str, target: T, window: &mut Window, cx: &mut App) -> T
    where
        T: Interpolate + PartialEq + 'static,
    {
        self.ease_with(name, target, eased(CONTROL), window, cx)
    }

    /// Eases the value `name` of the element towards `target` as [`Self::ease`] does, on the
    /// transition `policy`.
    pub fn ease_with<T>(
        &self,
        name: &'static str,
        target: T,
        policy: Transition,
        window: &mut Window,
        cx: &mut App,
    ) -> T
    where
        T: Interpolate + PartialEq + 'static,
    {
        let state = self.tracked.read(cx).eased::<T>(name);
        state.sample(target, policy, window, cx).value
    }

    /// The edge of the element, easing from `resting` to `hovered` as the pointer comes over
    /// it.
    pub fn eased_edge(
        &self,
        resting: Hsla,
        hovered: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) -> Hsla {
        let target = if self.hovered(cx) { hovered } else { resting };
        self.ease("edge", target, window, cx)
    }

    /// The fill of the element, easing from `resting` to `pressed` as the pointer holds it
    /// pressed.
    pub fn eased_fill(
        &self,
        resting: Hsla,
        pressed: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) -> Hsla {
        let target = if self.pressed(cx) { pressed } else { resting };
        self.ease("fill", target, window, cx)
    }

    /// Keeps this state in step with the pointer over `element`. A press ends wherever the
    /// button is released.
    pub fn attach(&self, element: Stateful<Div>) -> Stateful<Div> {
        let (hovered, pressed) = (self.tracked.clone(), self.tracked.clone());
        let (pressed_up, pressed_out) = (self.tracked.clone(), self.tracked.clone());
        element
            .on_hover(move |now, _, cx| set_hovered(&hovered, *now, cx))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                set_pressed(&pressed, true, cx)
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                set_pressed(&pressed_up, false, cx)
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                set_pressed(&pressed_out, false, cx)
            })
    }
}

/// Renders again only when the pointer comes over the element or leaves it.
fn set_hovered(tracked: &Entity<Tracked>, hovered: bool, cx: &mut App) {
    tracked.update(cx, |tracked, cx| {
        if tracked.hovered != hovered {
            tracked.hovered = hovered;
            cx.notify();
        }
    });
}

/// Renders again only when the press starts or ends.
fn set_pressed(tracked: &Entity<Tracked>, pressed: bool, cx: &mut App) {
    tracked.update(cx, |tracked, cx| {
        if tracked.pressed != pressed {
            tracked.pressed = pressed;
            cx.notify();
        }
    });
}
