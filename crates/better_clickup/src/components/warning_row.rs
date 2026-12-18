//! A row that reports a failure: a warning sign, what went wrong, and what can be done about it,
//! such as trying again or closing the message. Callers give it its surface.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, Div, InteractiveElement, Interactivity, IntoElement, ParentElement as _,
    RenderOnce, StyleRefinement, Styled, Window, px, rgb,
};

use crate::theme::metrics::RADIUS_CARD;
use crate::theme::palette::colors;

const SIGN_SIZE: f32 = 16.;

#[derive(IntoElement)]
pub struct WarningRow {
    base: Div,
    message: Div,
    action: Option<AnyElement>,
}

impl WarningRow {
    /// A row telling `message`, which takes the width the sign and the action leave.
    pub fn new(message: Div) -> Self {
        Self {
            base: h_flex()
                .gap(px(10.))
                .py(px(8.))
                .pl(px(14.))
                .pr(px(8.))
                .rounded(px(RADIUS_CARD)),
            message,
            action: None,
        }
    }

    /// What can be done about the failure, at the right end of the row.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl Styled for WarningRow {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for WarningRow {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for WarningRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let sign = Icon::new(IconName::TriangleAlert)
            .size(px(SIGN_SIZE))
            .text_color(rgb(colors().danger));
        self.base
            .child(sign)
            .child(self.message.flex_1().min_w_0())
            .children(self.action)
    }
}
