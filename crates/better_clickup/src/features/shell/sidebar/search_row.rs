//! The Search row at the top of the sidebar: it opens the Command palette, and shows the
//! shortcut that does the same.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, px, rgb,
};

use crate::components::{HoverSurface, KeyCap};
use crate::features::command_palette::{Toggle, shortcut_label};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::palette::colors;

const HEIGHT: f32 = 36.;
const ICON_SIZE: f32 = 16.;

#[derive(IntoElement)]
pub(super) struct SearchRow;

impl RenderOnce for SearchRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        HoverSurface::new("sidebar-search", px(RADIUS_CONTROL))
            .resting(rgb(colors().background))
            .foreground(rgb(colors().muted))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(HEIGHT))
            .px(px(10.))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Toggle), cx))
            .child(Icon::new(IconName::Search).size(px(ICON_SIZE)))
            .child(div().flex_1().min_w_0().child("Search"))
            .child(
                KeyCap::new(shortcut_label(cx))
                    .outlined()
                    .px(px(6.))
                    .py(px(2.)),
            )
    }
}
