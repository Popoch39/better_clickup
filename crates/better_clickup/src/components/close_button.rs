//! The square button that closes a panel or a message: a cross on a hover surface.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, Hsla, IntoElement, ParentElement as _, Pixels, RenderOnce,
    Styled as _, Window, px,
};

use super::HoverSurface;
use crate::theme::metrics::RADIUS_ROW;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct CloseButton {
    id: ElementId,
    side: Pixels,
    icon_size: Pixels,
    foreground: Option<Hsla>,
    on_click: Option<ClickHandler>,
}

impl CloseButton {
    /// A button `side` square, with a cross of `icon_size`.
    pub fn new(id: impl Into<ElementId>, side: Pixels, icon_size: Pixels) -> Self {
        Self {
            id: id.into(),
            side,
            icon_size,
            foreground: None,
            on_click: None,
        }
    }

    /// The colour of the cross, in place of the surface's own.
    pub fn foreground(mut self, color: impl Into<Hsla>) -> Self {
        self.foreground = Some(color.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for CloseButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        HoverSurface::new(self.id, px(RADIUS_ROW))
            .when_some(self.foreground, HoverSurface::foreground)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.side)
            .when_some(self.on_click, HoverSurface::on_click)
            .child(Icon::new(IconName::Close).size(self.icon_size))
    }
}
