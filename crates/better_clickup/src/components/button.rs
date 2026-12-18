//! A Spatial button: ink for the main action of a screen, accent for a call to action, outline and
//! ghost for the others. Its fill (and the edge of an outline button) eases between rest and hover, it gives in under a press, and an accent ring eases in around it while it holds
//! keyboard focus. gpui-kit's button underneath keeps the keyboard activation, the spinner and the
//! accessibility; this one only draws.

use gpui_kit::component::button::{Button as KitButton, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{FocusableExt as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px, rgb,
};

use super::PointerState;
use super::hover_surface::{PRESS_INSET, fill_layer};
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const HEIGHT: f32 = 40.;
/// The space on each side of the content of a button as wide as its content.
pub const HUG_PADDING: f32 = 16.;
/// The space between the leading mark of a button and its label.
const LEADING_GAP: f32 = 8.;
/// The focus ring: an outline this wide, this far outside the button.
const RING_WIDTH: f32 = 2.;
const RING_GAP: f32 = 2.;
/// How much of the text colour of an ink panel fills a button laid on it under the pointer.
const ON_INK_HOVER: f32 = 0.12;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
/// Builds the leading mark of a button from how far the pointer has eased over it, 0 to 1.
type LeadingMark = Box<dyn FnOnce(f32) -> AnyElement + 'static>;

#[derive(Clone, Copy)]
pub enum ButtonKind {
    /// The main action: an ink fill.
    Ink,
    /// The call to action of a form: an accent fill.
    Accent,
    /// A secondary action that stands on its own: white, with an edge.
    Outline,
    /// A secondary action: no fill until the pointer comes.
    Ghost,
    /// An action laid on an ink panel, such as Undo in a toast: accent text, and a faint light
    /// fill under the pointer.
    OnInk,
}

/// The colours and weight a kind of button is drawn in.
struct Look {
    rest: Hsla,
    hover: Hsla,
    /// The edge at rest and under the pointer, for a kind that has one.
    edge: Option<(Hsla, Hsla)>,
    text: Hsla,
    weight: FontWeight,
}

impl ButtonKind {
    fn look(self) -> Look {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        match self {
            Self::Ink => Look {
                rest: color(colors().ink),
                hover: color(colors().ink_hover),
                edge: None,
                text: color(colors().on_ink),
                weight: FontWeight::SEMIBOLD,
            },
            Self::Accent => Look {
                rest: color(colors().accent),
                hover: color(colors().accent_hover),
                edge: None,
                text: color(colors().on_accent),
                weight: FontWeight::SEMIBOLD,
            },
            Self::Outline => Look {
                rest: color(colors().surface),
                hover: color(colors().well),
                edge: Some((color(colors().border), color(colors().border_strong))),
                text: color(colors().ink),
                weight: FontWeight::MEDIUM,
            },
            // Transparent as the hover fill itself, so that only its opacity eases.
            Self::Ghost => Look {
                rest: color(colors().hover).opacity(0.),
                hover: color(colors().hover),
                edge: None,
                text: color(colors().ink),
                weight: FontWeight::MEDIUM,
            },
            // Transparent as the hover fill itself, so that only its opacity eases.
            Self::OnInk => Look {
                rest: color(colors().on_ink_panel).opacity(0.),
                hover: color(colors().on_ink_panel).opacity(ON_INK_HOVER),
                edge: None,
                text: color(colors().accent),
                weight: FontWeight::SEMIBOLD,
            },
        }
    }
}

/// Fills the width it is given, unless it [`hug`](Self::hug)s its content.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    kind: ButtonKind,
    label: SharedString,
    height: f32,
    hug: bool,
    text_color: Option<Hsla>,
    leading: Option<LeadingMark>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, kind: ButtonKind, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            height: HEIGHT,
            hug: false,
            text_color: None,
            leading: None,
            on_click: None,
        }
    }

    /// How tall the button is, in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Makes the button as wide as its content, rather than as wide as it is given.
    pub fn hug(mut self) -> Self {
        self.hug = true;
        self
    }

    /// Draws the label in `color` rather than in the colour of the kind.
    pub fn text_color(mut self, color: impl Into<Hsla>) -> Self {
        self.text_color = Some(color.into());
        self
    }

    /// A mark before the label, such as an icon, built from how far the pointer has eased over
    /// the button, from 0 to 1, for a mark that answers it.
    pub fn leading<E: IntoElement>(mut self, mark: impl FnOnce(f32) -> E + 'static) -> Self {
        self.leading = Some(Box::new(move |hover| mark(hover).into_any_element()));
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// The fill the button eases towards, and its edge.
    fn targets(look: &Look, hovered: bool) -> (Hsla, Option<Hsla>) {
        let fill = if hovered { look.hover } else { look.rest };
        let edge = look
            .edge
            .map(|(rest, hover)| if hovered { hover } else { rest });
        (fill, edge)
    }

    /// gpui-kit's button, transparent, over the fill: it takes the focus, the keys and the
    /// clicks. A leading mark and the label are its content, in that order.
    fn kit_button(
        self,
        mark: Option<AnyElement>,
        look: &Look,
        focus_handle: &FocusHandle,
        cx: &App,
    ) -> KitButton {
        let text = self.text_color.unwrap_or(look.text);
        let colors = ButtonCustomVariant::new(cx)
            .foreground(text)
            .hover_foreground(text);
        let button = KitButton::new("button")
            .custom(colors)
            .track_focus(focus_handle)
            .focus_ring(false)
            .with_size(px(self.height))
            .size_full()
            .font_weight(look.weight);
        let button = match mark {
            Some(mark) => button.accessibility_label(self.label.clone()).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(LEADING_GAP))
                    .child(mark)
                    .child(self.label),
            ),
            None => button.label(self.label),
        };
        button.when_some(self.on_click, |button, handler| {
            button.on_click(move |event, window, cx| handler(event, window, cx))
        })
    }
}

impl RenderOnce for Button {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let (height, hug) = (self.height, self.hug);
        let look = self.kind.look();
        let pointer = PointerState::track(&id, window, cx);
        let focus_handle = window
            .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // As CSS `:focus-visible` decides: a click focuses the button without a ring.
        let focus_visible = focus_handle.is_focused(window) && window.last_input_was_keyboard();
        let (hovered, pressed) = (pointer.hovered(cx), pointer.pressed(cx));
        let (fill_target, edge_target) = Self::targets(&look, hovered);
        let fill = ease_control((id.clone(), "fill"), fill_target, window, cx);
        let edge = edge_target.map(|edge| ease_control((id.clone(), "edge"), edge, window, cx));
        let inset_target = if pressed { PRESS_INSET } else { 0. };
        let inset = ease_control((id.clone(), "press"), inset_target, window, cx);
        let ring_target = if focus_visible { 1. } else { 0. };
        let ring = ease_control((id.clone(), "ring"), ring_target, window, cx);

        let mark = self.leading.take().map(|mark| {
            let hover = ease_control(
                (id.clone(), "hover"),
                f32::from(u8::from(hovered)),
                window,
                cx,
            );
            mark(hover)
        });
        let button = self.kit_button(mark, &look, &focus_handle, cx);
        let fill = fill_layer(fill, inset, px(RADIUS_CARD))
            .when_some(edge, |layer, edge| layer.border_1().border_color(edge));
        pointer
            .attach(div().id(id))
            .relative()
            .h(px(height))
            .map(|this| {
                if hug {
                    this.flex_none().px(px(HUG_PADDING))
                } else {
                    this.w_full()
                }
            })
            .child(fill)
            .when(ring > 0., |this| this.child(focus_ring(ring)))
            .child(button)
    }
}

/// The accent outline of keyboard focus, `opacity` of the way in.
fn focus_ring(opacity: f32) -> AnyElement {
    let offset = -(RING_GAP + RING_WIDTH);
    let accent: Hsla = rgb(colors().accent).into();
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
