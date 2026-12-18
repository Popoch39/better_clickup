//! One Comment of a Task: who wrote it and when, what they wrote, with its Mentions as tokens,
//! who it is assigned to, and its thread, which unfolds under it (see `comment_thread.rs`).
//! A Comment the user just posted rises in, faded while ClickUp takes it; one of theirs offers a
//! menu to delete it, and folds away while it is deleted. A top-level Comment offers "Reply" on
//! hover, which unfolds its thread with the reply composer at its end.

use std::ops::Range;
use std::time::SystemTime;

use clickup::{Comment, User, UserGroup};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Div, ElementId, Entity, FontWeight, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, StyledText, Window, div, px, relative, rgb,
};

use super::comment_assignment::AssignmentLine;
use super::comment_composer::CommentComposer;
use super::comment_images::CommentImages;
use super::comment_thread::CommentThread;
use crate::components::{Avatar, HoverSurface, PointerState, fold_away};
use crate::features::board::state::Board;
use crate::format::relative_time;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{ease_control, rise_in};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const AVATAR_SIDE: f32 = 28.;
const LINE_HEIGHT: f32 = 1.5;
/// The bubble that holds what the Comment says: rounded but for the corner by its author.
const BUBBLE_RADIUS: f32 = 12.;
const BUBBLE_TAIL_RADIUS: f32 = 4.;
const BUBBLE_PADDING_X: f32 = 12.;
const BUBBLE_PADDING_Y: f32 = 10.;
/// How faded a Comment is while ClickUp takes it.
const SENDING_OPACITY: f32 = 0.55;
const MORE_SIDE: f32 = 26.;
const MORE_ICON_SIZE: f32 = 16.;
const REPLY_HEIGHT: f32 = 20.;
const REPLY_PADDING_X: f32 = 6.;
/// How strongly the accent tints the ground of a Mention of the Authorized User.
const OWN_MENTION_TINT: f32 = 0.14;

#[derive(IntoElement)]
pub(super) struct CommentRow {
    board: Entity<Board>,
    comment_id: String,
    /// Whether the Authorized User wrote it, and so may delete it.
    own: bool,
    /// The space under the Comment, which folds away with it.
    gap: f32,
    avatar: Avatar,
    author: SharedString,
    /// "· 35m ago", unless the date of the Comment did not read.
    age: Option<SharedString>,
    /// What the Comment says, unless it holds only images.
    text: Option<SharedString>,
    /// Where its Mentions sit in the text, and whether each concerns the Authorized User: names
    /// them or one of their User groups.
    mentions: Vec<(Range<usize>, bool)>,
    images: Option<CommentImages>,
    assignment: Option<AssignmentLine>,
    thread: CommentThread,
    /// Whether it offers "Reply": a top-level Comment, with a composer for its thread.
    repliable: bool,
}

impl CommentRow {
    /// `comment`, of the selected Task of `board`, as `me`, the Authorized User, who belongs to
    /// `my_groups`, sees it, with `gap` under it.
    pub(super) fn new(
        comment: &Comment,
        board: &Entity<Board>,
        (me, my_groups): (&User, &[UserGroup]),
        gap: f32,
    ) -> Self {
        let age = comment.date.map(|date| {
            let elapsed = SystemTime::now().duration_since(date).unwrap_or_default();
            format!("· {}", relative_time(elapsed)).into()
        });
        Self {
            board: board.clone(),
            comment_id: comment.id.clone(),
            own: comment.author.id == me.id,
            gap,
            avatar: Avatar::for_user(&comment.author, px(AVATAR_SIDE)),
            author: comment.author.username.clone().into(),
            age,
            text: (!comment.text.is_empty()).then(|| comment.text.clone().into()),
            mentions: comment
                .mentions
                .iter()
                .map(|mention| (mention.range.clone(), mention.concerns(me, my_groups)))
                .collect(),
            images: CommentImages::of(&comment.id, &comment.images, board),
            assignment: comment
                .assignment
                .as_ref()
                .map(|assignment| AssignmentLine::of(assignment, me)),
            thread: CommentThread::of(comment, board),
            repliable: false,
        }
    }

    /// The Comment offering "Reply", which unfolds its thread with `composer` at its end.
    pub(super) fn with_replies(mut self, composer: &Entity<CommentComposer>) -> Self {
        self.thread = self.thread.with_composer(composer);
        self.repliable = true;
        self
    }

    /// The Comment without the menu to delete it, even when the Authorized User wrote it.
    pub(super) fn without_menu(mut self) -> Self {
        self.own = false;
        self
    }

    /// Who wrote the Comment, and when; that it is sending while ClickUp takes it. `reply` ends
    /// it, when the Comment offers it.
    fn byline(&mut self, sending: bool, reply: Option<HoverSurface>) -> gpui_kit::Div {
        let age = if sending {
            Some("· Sending\u{2026}".into())
        } else {
            self.age.take()
        };
        h_flex()
            .gap(px(4.))
            .text_size(px(SMALL_TEXT_SIZE))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.author.clone()),
            )
            .when_some(age, |byline, age: SharedString| {
                byline.child(div().flex_none().text_color(rgb(colors().muted)).child(age))
            })
            .when_some(reply, |byline, reply| {
                byline.child(div().flex_1()).child(reply)
            })
    }
}

impl RenderOnce for CommentRow {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (sending, deleting) = {
            let board = self.board.read(cx);
            (
                board.comment_is_sending(&self.comment_id)
                    || board.reply_is_sending(&self.comment_id),
                board.comment_is_deleting(&self.comment_id),
            )
        };
        let id = ElementId::Name(format!("comment-{}", self.comment_id).into());
        let pointer = PointerState::track(&id, window, cx);
        let deletable = self.own && !sending && !deleting;
        let actions = ease_control(
            (id.clone(), "actions"),
            if deletable && pointer.hovered(cx) {
                1.
            } else {
                0.
            },
            window,
            cx,
        );
        let repliable = self.repliable && !sending && !deleting;
        let reply = repliable.then(|| {
            let shown = ease_control(
                (id.clone(), "reply"),
                if pointer.hovered(cx) { 1. } else { 0. },
                window,
                cx,
            );
            reply_button(&id, &self.board, &self.comment_id, shown)
        });
        let opacity = ease_control(
            (id.clone(), "sent"),
            if sending { SENDING_OPACITY } else { 1. },
            window,
            cx,
        );
        let content = v_flex()
            .flex_1()
            .min_w_0()
            .child(self.byline(sending, reply))
            .children(self.text.take().map(|text| bubble(text, &self.mentions)))
            .children(self.images.take())
            .children(self.assignment.take())
            .child(self.thread);
        let row = pointer
            .attach(h_flex().id(id.clone()))
            .items_start()
            .gap(px(10.))
            .pb(px(self.gap))
            .line_height(relative(LINE_HEIGHT))
            .opacity(opacity)
            .child(self.avatar)
            .child(content);
        let row = if deletable {
            let (board, comment_id) = (self.board.clone(), self.comment_id.clone());
            row.child(more_button(&id, &self.board, &self.comment_id, actions))
                .context_menu(move |menu, _, _| comment_menu(menu, &board, &comment_id))
                .into_any_element()
        } else {
            row.into_any_element()
        };
        leave_or_arrive(div().child(row), &self.comment_id, sending, deleting)
    }
}

/// What the Comment says, in a sunken bubble under its byline, as the Spatial activity shows it,
/// with its `mentions` as tokens.
fn bubble(text: SharedString, mentions: &[(Range<usize>, bool)]) -> Div {
    let highlights = mentions
        .iter()
        .map(|(range, mine)| (range.clone(), mention_style(*mine)));
    div()
        .mt(px(4.))
        .px(px(BUBBLE_PADDING_X))
        .py(px(BUBBLE_PADDING_Y))
        .rounded(px(BUBBLE_RADIUS))
        .rounded_tl(px(BUBBLE_TAIL_RADIUS))
        .bg(rgb(colors().background))
        .child(StyledText::new(text).with_highlights(highlights))
}

/// A Mention in the accent tint; one of the Authorized User or of one of their User groups
/// (`mine`) also on a light accent ground, so that what concerns them stands out of a long
/// Comment.
fn mention_style(mine: bool) -> HighlightStyle {
    let accent: Hsla = rgb(colors().accent).into();
    HighlightStyle {
        color: Some(accent),
        font_weight: Some(if mine {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        }),
        background_color: mine.then(|| accent.opacity(OWN_MENTION_TINT)),
        ..HighlightStyle::default()
    }
}

/// `row` folding away while its Comment is deleted, rising in while it is sending, else as it
/// is.
fn leave_or_arrive(row: Div, comment_id: &str, sending: bool, deleting: bool) -> AnyElement {
    if deleting {
        let id = ElementId::Name(format!("comment-leaving-{comment_id}").into());
        return fold_away(row, id).into_any_element();
    }
    if sending {
        let id = ElementId::Name(format!("comment-arriving-{comment_id}").into());
        return rise_in(row, id).into_any_element();
    }
    row.into_any_element()
}

/// "Reply", as visible as `opacity`: it unfolds the thread of the Comment `comment_id` with
/// the reply composer at its end, which takes the keyboard. Hidden, it takes no click.
fn reply_button(
    row_id: &ElementId,
    board: &Entity<Board>,
    comment_id: &str,
    opacity: f32,
) -> HoverSurface {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    HoverSurface::new(
        ElementId::Name(format!("{row_id}-reply").into()),
        px(RADIUS_ROW),
    )
    .foreground(rgb(colors().muted))
    .flex()
    .flex_none()
    .items_center()
    .h(px(REPLY_HEIGHT))
    .px(px(REPLY_PADDING_X))
    // The fill reaches past the end of the byline, the label lining up with it.
    .mr(px(-REPLY_PADDING_X))
    .font_weight(FontWeight::MEDIUM)
    .opacity(opacity)
    .child("Reply")
    .when(opacity > 0., |button| {
        button.on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.reply_to(&comment_id, cx));
        })
    })
}

/// The button that opens the menu of a Comment of the Authorized User, as visible as `opacity`.
fn more_button(
    row_id: &ElementId,
    board: &Entity<Board>,
    comment_id: &str,
    opacity: f32,
) -> impl IntoElement {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    HoverSurface::new(ElementId::Name(format!("{row_id}-more").into()), px(8.))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MORE_SIDE))
        .opacity(opacity)
        .child(Icon::new(IconName::Ellipsis).size(px(MORE_ICON_SIZE)))
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            comment_menu(menu, &board, &comment_id)
        })
}

/// What the user can do with a Comment of theirs: delete it, once they confirm.
fn comment_menu(menu: PopupMenu, board: &Entity<Board>, comment_id: &str) -> PopupMenu {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    menu.accessibility_label("Comment").item(
        PopupMenuItem::new("Delete comment")
            .icon(IconName::Trash)
            .danger()
            .on_click(move |_, window, cx| confirm_delete(&board, &comment_id, window, cx)),
    )
}

/// Asks the user to confirm before the Comment `comment_id` is deleted, which cannot be undone.
fn confirm_delete(board: &Entity<Board>, comment_id: &str, window: &mut Window, cx: &mut App) {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (board, comment_id) = (board.clone(), comment_id.clone());
        alert
            .confirm()
            .title("Delete this comment?")
            .description("It is deleted from ClickUp with its replies. This cannot be undone.")
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .cancel_text("Keep")
            .on_ok(move |_, _, cx| {
                board.update(cx, |board, cx| board.delete_comment(&comment_id, cx));
                true
            })
    });
}
