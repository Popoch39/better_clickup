//! A clickable surface of the Spatial design, as its `.hv` and `.ink` buttons: its fill eases
//! in under the pointer and draws in under a press. An ink surface marks the current place, such
//! as the open List or the Spaces entry of the rail. It can open a gpui-kit dropdown menu, and
//! keeps its hover fill while the menu is open. It can hold a child that shows only under the
//! pointer, such as the star of a row of the sidebar.

use gpui_kit::component::Selectable;
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Hsla, InteractiveElement, Interactivity,
    IntoElement, ParentElement, Pixels, RenderOnce, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div, relative, rgb,
};

use super::PointerState;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// How far the fill draws in on each side under a press, as a share of the surface's size. The
/// design scales a pressed button to 0.96; gpui has no transform, so the fill shrinks instead.
pub(super) const PRESS_INSET: f32 = 0.02;

/// What a click on a surface does.
pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct HoverSurface {
    id: ElementId,
    base: Stateful<Div>,
    children: Vec<AnyElement>,
    /// A child shown only under the pointer, with its place among the children.
    revealed: Option<(usize, AnyElement)>,
    radius: Pixels,
    ink: bool,
    /// The fill of the surface while the pointer is away, for one that shows as a well.
    rest: Option<Hsla>,
    /// Whether the menu the surface opens is open.
    open: bool,
    foreground: Hsla,
    /// The fill under the pointer, for a surface that does not take the design's usual one.
    hover: Option<Hsla>,
    /// How far the fill draws in under a press, as a share of the surface's size.
    press_inset: f32,
    on_click: Option<ClickHandler>,
}

impl HoverSurface {
    /// `id` tells this surface from its siblings and keeps its state across renders; `radius`
    /// rounds its fill.
    pub fn new(id: impl Into<ElementId>, radius: Pixels) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            children: Vec::new(),
            revealed: None,
            radius,
            ink: false,
            rest: None,
            open: false,
            foreground: rgb(colors().text_strong).into(),
            hover: None,
            press_inset: PRESS_INSET,
            on_click: None,
        }
    }

    /// Fills the surface with ink, for the current place.
    pub fn ink(mut self, ink: bool) -> Self {
        self.ink = ink;
        self
    }

    /// Fills the surface with `color` while the pointer is away, for a control that shows as a
    /// well, such as the Search row of the sidebar.
    pub fn resting(mut self, color: impl Into<Hsla>) -> Self {
        self.rest = Some(color.into());
        self
    }

    /// The colour of the text and icons while the surface is not ink.
    pub fn foreground(mut self, color: impl Into<Hsla>) -> Self {
        self.foreground = color.into();
        self
    }

    /// Fills the surface with `color` under the pointer, in place of the design's usual hover.
    pub fn hover_fill(mut self, color: impl Into<Hsla>) -> Self {
        self.hover = Some(color.into());
        self
    }

    /// Draws the fill in by `inset` of the surface's size on each side under a press, for a
    /// small surface the design presses deeper.
    pub fn press_inset(mut self, inset: f32) -> Self {
        self.press_inset = inset;
        self
    }

    /// Shows `child` after the children given so far, only while the pointer is over the
    /// surface: it eases in and out with the pointer. For a shortcut to a command that stays
    /// reachable without the pointer, such as from a context menu.
    pub fn revealed(mut self, child: impl IntoElement) -> Self {
        self.revealed = Some((self.children.len(), child.into_any_element()));
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// The fill the surface eases towards.
    fn fill_target(&self, hovered: bool) -> Hsla {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        match (self.ink, hovered || self.open) {
            (true, false) => color(colors().current),
            (true, true) => color(colors().current_hover),
            (false, true) => self.hover.unwrap_or(color(colors().hover)),
            // Transparent as the hover fill itself, so that only its opacity eases.
            (false, false) => self
                .rest
                .unwrap_or(self.hover.unwrap_or(color(colors().hover)).opacity(0.)),
        }
    }
}

impl Styled for HoverSurface {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for HoverSurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for HoverSurface {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

/// A tooltip, among others, takes the id of the surface.
impl StatefulInteractiveElement for HoverSurface {}

/// A dropdown menu marks its trigger selected while it is open.
impl Selectable for HoverSurface {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl DropdownMenu for HoverSurface {}

impl RenderOnce for HoverSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let pointer = PointerState::track(&id, window, cx);
        let hovered = pointer.hovered(cx);
        let fill_target = self.fill_target(hovered);
        let fill = ease_control((id.clone(), "fill"), fill_target, window, cx);
        let inset_target = if pointer.pressed(cx) {
            self.press_inset
        } else {
            0.
        };
        let inset = ease_control((id.clone(), "press"), inset_target, window, cx);
        let text_target = if self.ink {
            rgb(colors().on_current).into()
        } else {
            self.foreground
        };
        let text = ease_control((id.clone(), "text"), text_target, window, cx);
        let mut children = self.children;
        if let Some((index, child)) = self.revealed {
            let presence = ease_control((id, "revealed"), f32::from(u8::from(hovered)), window, cx);
            // Gone once it has faded out: the surfaces not under the pointer draw no such child.
            if hovered || presence > 0. {
                let child = div().flex().flex_none().opacity(presence).child(child);
                children.insert(index.min(children.len()), child.into_any_element());
            }
        }

        pointer
            .attach(self.base)
            .relative()
            .cursor_pointer()
            .text_color(text)
            .when_some(self.on_click, |surface, handler| surface.on_click(handler))
            .child(fill_layer(fill, inset, self.radius))
            .children(children)
    }
}

/// The fill, under the content, drawn in by `inset` of the surface's size on each side.
pub(super) fn fill_layer(fill: Hsla, inset: f32, radius: Pixels) -> Div {
    div()
        .absolute()
        .top(relative(inset))
        .bottom(relative(inset))
        .left(relative(inset))
        .right(relative(inset))
        .rounded(radius)
        .bg(fill)
}
