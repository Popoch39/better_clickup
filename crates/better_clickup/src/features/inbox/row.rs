//! One Notification of the Inbox: the author's avatar, what they did and on which Task, an
//! excerpt of the Comment, how long ago, and a dot while it is unread. A click opens its Task at
//! the Comment, and marks it read.

use std::borrow::Cow;
use std::time::SystemTime;

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Div, ElementId, Entity, FontWeight, HighlightStyle, Hsla, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, StyledText, Window, div, px, relative, rgb,
};

use crate::components::{Avatar, HoverSurface};
use crate::format::relative_time;
use crate::inbox::InboxEntry;
use crate::session::{NotificationKind, Session};
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE};

const AVATAR_SIDE: f32 = 30.;
const UNREAD_DOT_SIDE: f32 = 8.;
const TIME_SIZE: f32 = 11.;
const LINE_HEIGHT: f32 = 1.4;
/// The design presses a row to 0.99: its fill draws in that far.
const PRESS_INSET: f32 = 0.005;

#[derive(IntoElement)]
pub(super) struct InboxRow {
    session: Entity<Session>,
    comment_id: String,
    avatar: Avatar,
    /// "Sam mentioned you on Ship the release", the author in bold.
    headline: SharedString,
    author_len: usize,
    excerpt: SharedString,
    /// "2h ago".
    age: SharedString,
    unread: bool,
}

impl InboxRow {
    /// The row of `entry`, as of `now`, which opens it through `session`.
    pub(super) fn new(entry: &InboxEntry, session: &Entity<Session>, now: SystemTime) -> Self {
        let notification = &entry.notification;
        let author = notification.author.username.as_str();
        let headline = format!(
            "{author} {} on {}",
            what_happened(&notification.kind),
            notification.task.name
        );
        let elapsed = now.duration_since(notification.date).unwrap_or_default();
        Self {
            session: session.clone(),
            comment_id: notification.comment_id.clone(),
            avatar: Avatar::for_user(&notification.author, px(AVATAR_SIDE)),
            headline: headline.into(),
            author_len: author.len(),
            excerpt: notification.excerpt().into(),
            age: relative_time(elapsed).into(),
            unread: !entry.read,
        }
    }
}

/// What the author did, as the line of a row says it before the name of the Task.
fn what_happened(kind: &NotificationKind) -> Cow<'static, str> {
    match kind {
        NotificationKind::Mentioned => "mentioned you".into(),
        NotificationKind::MentionedUserGroup { name } => format!("mentioned {name}").into(),
        NotificationKind::AssignedComment => "assigned you a comment".into(),
        NotificationKind::RepliedToYou => "replied to your comment".into(),
    }
}

impl RenderOnce for InboxRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(format!("inbox-row-{}", self.comment_id).into());
        // The dot fades away as the Notification is read, rather than vanishing.
        let unread = ease_control(
            (id.clone(), "unread"),
            f32::from(u8::from(self.unread)),
            window,
            cx,
        );
        let (session, comment_id) = (self.session, self.comment_id);
        HoverSurface::new(id, px(RADIUS_CARD))
            .hover_fill(rgb(colors().background))
            .press_inset(PRESS_INSET)
            .foreground(rgb(colors().ink))
            .flex()
            .items_start()
            .gap(px(10.))
            .p(px(10.))
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.open_notification(&comment_id, cx));
            })
            .child(self.avatar)
            .child(said(self.headline, self.author_len, self.excerpt))
            .child(age_and_dot(self.age, unread))
    }
}

/// What happened, the author in bold, and the excerpt of the Comment under it, each on one line.
fn said(headline: SharedString, author_len: usize, excerpt: SharedString) -> Div {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..HighlightStyle::default()
    };
    v_flex()
        .flex_1()
        .min_w_0()
        .text_size(px(TEXT_SIZE))
        .line_height(relative(LINE_HEIGHT))
        .child(
            div()
                .truncate()
                .child(StyledText::new(headline).with_highlights([(0..author_len, bold)])),
        )
        .child(
            div()
                .truncate()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(excerpt),
        )
}

/// How long ago, and under it the dot of an unread Notification, as visible as `unread`.
fn age_and_dot(age: SharedString, unread: f32) -> Div {
    let accent: Hsla = rgb(colors().accent).into();
    v_flex()
        .flex_none()
        .items_end()
        .gap(px(6.))
        .text_size(px(TIME_SIZE))
        .text_color(rgb(colors().muted))
        .child(age)
        .child(
            div()
                .size(px(UNREAD_DOT_SIDE))
                .rounded_full()
                .bg(accent.opacity(unread)),
        )
}
