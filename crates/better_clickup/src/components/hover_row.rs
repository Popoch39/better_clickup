//! A clickable row whose highlight fades in and out under the pointer.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement as _,
    IntoElement, ParentElement, RenderOnce, SharedString, SpringAnimation,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
};

use crate::theme::motion;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct HoverRow {
    id: SharedString,
    base: Div,
    on_click: Option<ClickHandler>,
}

impl HoverRow {
    /// `id` tells this row from its siblings, and keeps its highlight across renders.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            base: div(),
            on_click: None,
        }
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Styled for HoverRow {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for HoverRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements);
    }
}

impl RenderOnce for HoverRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::from(self.id);
        // gpui's own hover style switches at once: the row keeps whether it is hovered, and a
        // spring eases the highlight towards it.
        let hovered = window.use_keyed_state((id.clone(), "hovered"), cx, |_, _| false);
        let target = *hovered.read(cx);
        let highlight = cx.theme().list_hover;
        self.base
            .id(id.clone())
            .cursor_pointer()
            .on_hover(move |now_hovered, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    if *hovered != *now_hovered {
                        *hovered = *now_hovered;
                        cx.notify();
                    }
                });
            })
            .when_some(self.on_click, |row, handler| row.on_click(handler))
            .with_spring(
                (id, "highlight"),
                SpringAnimation::new(motion::HOVER).to(target),
                move |row, phase| row.bg(highlight.opacity(phase.0.clamp(0., 1.))),
            )
    }
}
