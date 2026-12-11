//! One Comment in the drawer: who wrote it and when, what they wrote, and how many replies it
//! has.

use std::time::SystemTime;

use clickup::Comment;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, px, relative, rgb,
};

use crate::components::Avatar;
use crate::format::{relative_time, replies_label};
use crate::theme::palette::MUTED;
use crate::theme::typography::SMALL_TEXT_SIZE;

const AVATAR_SIDE: f32 = 24.;
const LINE_HEIGHT: f32 = 1.45;

#[derive(IntoElement)]
pub(super) struct CommentRow {
    avatar: Avatar,
    author: SharedString,
    /// "· 35m ago", unless the date of the Comment did not read.
    age: Option<SharedString>,
    text: SharedString,
    replies: Option<SharedString>,
}

impl CommentRow {
    pub(super) fn new(comment: &Comment) -> Self {
        let age = comment.date.map(|date| {
            let elapsed = SystemTime::now().duration_since(date).unwrap_or_default();
            format!("· {}", relative_time(elapsed)).into()
        });
        Self {
            avatar: Avatar::for_user(&comment.author, px(AVATAR_SIDE)),
            author: comment.author.username.clone().into(),
            age,
            text: comment.text.clone().into(),
            replies: replies_label(comment.reply_count).map(Into::into),
        }
    }
}

impl RenderOnce for CommentRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let byline = h_flex()
            .gap(px(4.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.author),
            )
            .when_some(self.age, |byline, age| {
                byline.child(div().flex_none().text_color(rgb(MUTED)).child(age))
            });
        let replies = self.replies.map(|replies| {
            div()
                .mt(px(4.))
                .text_size(px(SMALL_TEXT_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(MUTED))
                .child(replies)
        });
        h_flex()
            .items_start()
            .gap(px(10.))
            .line_height(relative(LINE_HEIGHT))
            .child(self.avatar)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(byline)
                    .child(div().child(self.text))
                    .children(replies),
            )
    }
}
