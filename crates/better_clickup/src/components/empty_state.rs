//! What a place shows while it has nothing to show yet: an icon, a title and a hint at what to
//! do, centred where the content will be.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::theme::metrics::{RADIUS_PANEL, resting_shadow};
use crate::theme::palette::colors;
use crate::theme::typography::{TEXT_SIZE, Typography as _};

const ICON_BOX: f32 = 48.;
const ICON_SIZE: f32 = 22.;
const TITLE_SIZE: f32 = 20.;
const MAX_WIDTH: f32 = 320.;
const ACTION_WIDTH: f32 = 160.;

#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    title: SharedString,
    hint: SharedString,
    action: Option<AnyElement>,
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
            action: None,
        }
    }

    /// A control under the hint, such as a button that tries again.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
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
                        .text_color(rgb(colors().ink))
                        .child(self.title),
                )
                .child(
                    div()
                        .text_size(px(TEXT_SIZE))
                        .text_color(rgb(colors().muted))
                        .child(self.hint),
                )
                .when_some(self.action, |content, action| {
                    content.child(div().mt(px(8.)).w(px(ACTION_WIDTH)).child(action))
                }),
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
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .shadow(resting_shadow())
        .text_color(rgb(colors().text_secondary))
        .child(Icon::new(icon).size(px(ICON_SIZE)))
}
