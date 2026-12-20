//! The line under an Assigned Comment: who it is assigned to, and whether it is resolved.

use clickup::{CommentAssignment, User};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, rgb,
};

use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const ICON_SIZE: f32 = 14.;

#[derive(IntoElement)]
pub(super) struct AssignmentLine {
    /// "Assigned to Theo", "Assigned to you".
    label: SharedString,
    resolved: bool,
}

impl AssignmentLine {
    /// The line of `assignment`, as `me`, the Authorized User, reads it.
    pub(super) fn of(assignment: &CommentAssignment, me: &User) -> Self {
        let assignee = if assignment.assignee.id == me.id {
            "you"
        } else {
            assignment.assignee.username.as_str()
        };
        Self {
            label: format!("Assigned to {assignee}").into(),
            resolved: assignment.resolved,
        }
    }
}

impl RenderOnce for AssignmentLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (icon, icon_color, state) = if self.resolved {
            (IconName::CircleCheck, colors().success, "Resolved")
        } else {
            (IconName::CircleDashed, colors().muted, "Open")
        };
        h_flex()
            .mt(px(6.))
            .gap(px(6.))
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(colors().muted))
            .child(
                Icon::new(icon)
                    .size(px(ICON_SIZE))
                    .text_color(rgb(icon_color)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(colors().text_secondary))
                    .child(self.label),
            )
            .child(div().flex_none().child(format!("\u{00B7} {state}")))
    }
}
