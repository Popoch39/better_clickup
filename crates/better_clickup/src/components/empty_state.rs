//! What a place shows while it has nothing to show yet: an icon, a title and a hint at what to
//! do, centred where the content will be.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, rgb,
};

use crate::theme::metrics::{RADIUS_PANEL, resting_shadow};
use crate::theme::palette::{BORDER, INK, MUTED, SURFACE, TEXT_SECONDARY};
use crate::theme::typography::{TEXT_SIZE, Typography as _};

const ICON_BOX: f32 = 48.;
const ICON_SIZE: f32 = 22.;
const TITLE_SIZE: f32 = 20.;
const MAX_WIDTH: f32 = 320.;

#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    title: SharedString,
    hint: SharedString,
}

impl EmptyState {
    pub fn new(
        icon: IconName,
        title: impl Into<SharedString>,
        hint: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            title: title.into(),
            hint: hint.into(),
        }
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        v_flex().size_full().items_center().justify_center().child(
            v_flex()
                .max_w(px(MAX_WIDTH))
                .items_center()
                .gap(px(8.))
                .text_center()
                .child(icon_box(self.icon))
                .child(
                    div()
                        .mt(px(6.))
                        .display_font()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(TITLE_SIZE))
                        .text_color(rgb(INK))
                        .child(self.title),
                )
                .child(
                    div()
                        .text_size(px(TEXT_SIZE))
                        .text_color(rgb(MUTED))
                        .child(self.hint),
                ),
        )
    }
}

/// The icon, on a small surface of its own.
fn icon_box(icon: IconName) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(ICON_BOX))
        .rounded(px(RADIUS_PANEL))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .shadow(resting_shadow())
        .text_color(rgb(TEXT_SECONDARY))
        .child(Icon::new(icon).size(px(ICON_SIZE)))
}
