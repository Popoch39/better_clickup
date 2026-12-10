//! A Spatial button: ink for the main action of a screen, ghost for the others. Its fill eases
//! between rest, hover and disabled, it gives in under a press, and an accent ring eases in
//! around it while it holds keyboard focus. gpui-kit's button underneath keeps the keyboard
//! activation, the spinner and the accessibility; this one only draws.

use gpui_kit::base::transition;
use gpui_kit::component::button::{Button as KitButton, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, FocusableExt as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px,
    relative, rgb,
};

use super::PointerState;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::{ACCENT, BORDER, HOVER, INK, INK_HOVER, SURFACE};

const HEIGHT: f32 = 40.;
/// How far the fill draws in on each side under a press, as a share of the button's size. The
/// design scales a pressed button to 0.96; gpui has no transform, so the fill shrinks instead.
const PRESS_INSET: f32 = 0.02;
/// The focus ring: an outline this wide, this far outside the button.
const RING_WIDTH: f32 = 2.;
const RING_GAP: f32 = 2.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(Clone, Copy)]
pub enum ButtonKind {
    /// The main action: an ink fill.
    Ink,
    /// A secondary action: no fill until the pointer comes.
    Ghost,
}

/// The colours and weight a kind of button is drawn in.
struct Look {
    rest: Hsla,
    hover: Hsla,
    disabled: Hsla,
    text: Hsla,
    weight: FontWeight,
}

impl ButtonKind {
    fn look(self) -> Look {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        match self {
            Self::Ink => Look {
                rest: color(INK),
                hover: color(INK_HOVER),
                disabled: color(BORDER),
                text: color(SURFACE),
                weight: FontWeight::SEMIBOLD,
            },
            // Transparent as the hover fill itself, so that only its opacity eases.
            Self::Ghost => Look {
                rest: color(HOVER).opacity(0.),
                hover: color(HOVER),
                disabled: color(HOVER).opacity(0.),
                text: color(INK),
                weight: FontWeight::MEDIUM,
            },
        }
    }
}

/// Fills the width it is given.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    kind: ButtonKind,
    label: SharedString,
    loading: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, kind: ButtonKind, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            loading: false,
            disabled: false,
            on_click: None,
        }
    }

    /// Shows a spinner and ignores the pointer while the action it started runs.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    fn interactive(&self) -> bool {
        !self.disabled && !self.loading
    }

    /// The fill the button eases towards.
    fn fill_target(&self, look: &Look, pointer: &PointerState, cx: &App) -> Hsla {
        if self.disabled {
            look.disabled
        } else if self.interactive() && pointer.hovered(cx) {
            look.hover
        } else {
            look.rest
        }
    }

    /// gpui-kit's button, transparent, over the fill: it takes the focus, the keys and the
    /// clicks.
    fn kit_button(self, look: &Look, focus_handle: &FocusHandle, cx: &App) -> KitButton {
        let colors = ButtonCustomVariant::new(cx)
            .foreground(look.text)
            .hover_foreground(look.text);
        KitButton::new("button")
            .custom(colors)
            .label(self.label)
            .loading(self.loading)
            .disabled(self.disabled)
            .track_focus(focus_handle)
            .focus_ring(false)
            .with_size(px(HEIGHT))
            .size_full()
            .font_weight(look.weight)
            .when_some(self.on_click, |button, handler| {
                button.on_click(move |event, window, cx| handler(event, window, cx))
            })
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let look = self.kind.look();
        let pointer = PointerState::track(&id, window, cx);
        let focus_handle = window
            .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // As CSS `:focus-visible` decides: a click focuses the button without a ring.
        let focus_visible = focus_handle.is_focused(window) && window.last_input_was_keyboard();
        let pressed = self.interactive() && pointer.pressed(cx);

        let eased = || motion::eased(CONTROL);
        let fill_target = self.fill_target(&look, &pointer, cx);
        let fill = transition((id.clone(), "fill"), fill_target, eased(), window, cx);
        let inset_target = if pressed { PRESS_INSET } else { 0. };
        let inset = transition((id.clone(), "press"), inset_target, eased(), window, cx);
        let ring_target = if focus_visible { 1. } else { 0. };
        let ring = transition((id.clone(), "ring"), ring_target, eased(), window, cx);

        let button = self.kit_button(&look, &focus_handle, cx);
        pointer
            .attach(div().id(id))
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .child(fill_layer(fill, inset))
            .when(ring > 0., |this| this.child(focus_ring(ring)))
            .child(button)
    }
}

/// The fill, drawn in by `inset` of the button's size on each side.
fn fill_layer(fill: Hsla, inset: f32) -> AnyElement {
    div()
        .absolute()
        .top(relative(inset))
        .bottom(relative(inset))
        .left(relative(inset))
        .right(relative(inset))
        .rounded(px(RADIUS_CARD))
        .bg(fill)
        .into_any_element()
}

/// The accent outline of keyboard focus, `opacity` of the way in.
fn focus_ring(opacity: f32) -> AnyElement {
    let offset = -(RING_GAP + RING_WIDTH);
    let accent: Hsla = rgb(ACCENT).into();
    div()
        .absolute()
        .top(px(offset))
        .bottom(px(offset))
        .left(px(offset))
        .right(px(offset))
        .rounded(px(RADIUS_CARD + RING_GAP + RING_WIDTH))
        .border(px(RING_WIDTH))
        .border_color(accent.opacity(opacity))
        .into_any_element()
}
