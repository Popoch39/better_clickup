//! The thread of a Comment, under it: "N replies", which unfolds the replies indented under the
//! Comment, drawn like Comments, and folds them away again. The replies load as the thread
//! unfolds, a skeleton standing for them meanwhile; a failure to load them is told in the thread,
//! with a way to try again, and leaves the Comment as it is. While the user replies in it, the
//! reply composer closes the thread.

use std::f32::consts::FRAC_PI_2;

use clickup::{Comment, User, UserGroup};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, px, radians, relative, rgb,
};

use super::comment_composer::CommentComposer;
use super::comment_in_view::CommentAnchor;
use super::comment_row::CommentRow;
use crate::components::{Collapse, HoverSurface, Skeleton, WarningRow};
use crate::features::board::state::{Board, ThreadState};
use crate::format::{replies_failure_message, replies_label};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{ease_control, fade_in};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const TOGGLE_HEIGHT: f32 = 24.;
const TOGGLE_PADDING_X: f32 = 6.;
const CHEVRON_SIZE: f32 = 14.;
/// How far the replies sit in from the Comment, past the hairline that ties them to it.
const THREAD_INDENT: f32 = 12.;
/// The space above the replies, and between two of them.
const THREAD_GAP: f32 = 10.;
const SKELETON_AVATAR_SIDE: f32 = 28.;
const RETRY_HEIGHT: f32 = 28.;

#[derive(IntoElement)]
pub(super) struct CommentThread {
    board: Entity<Board>,
    comment_id: String,
    /// "1 reply", "3 replies"; none while it has no reply.
    label: Option<SharedString>,
    /// Where a reply is written, at the end of the thread while the user replies in it.
    composer: Option<Entity<CommentComposer>>,
    /// The Comment to bring into view, which may be one of its replies.
    in_view: Option<CommentAnchor>,
}

impl CommentThread {
    /// The thread of the Comment `comment` of the selected Task of `board`. It shows nothing
    /// while it has no reply and the user does not reply in it.
    pub(super) fn of(comment: &Comment, board: &Entity<Board>) -> Self {
        Self {
            label: replies_label(comment.reply_count).map(SharedString::from),
            board: board.clone(),
            comment_id: comment.id.clone(),
            composer: None,
            in_view: None,
        }
    }

    /// The thread whose reply `in_view` asks for, if any, is brought into view.
    pub(super) fn in_view(mut self, in_view: Option<&CommentAnchor>) -> Self {
        self.in_view = in_view.cloned();
        self
    }

    /// The thread with `composer` at its end while the user replies in it.
    pub(super) fn with_composer(mut self, composer: &Entity<CommentComposer>) -> Self {
        self.composer = Some(composer.clone());
        self
    }

    fn child_id(&self, name: &'static str) -> ElementId {
        ElementId::Name(format!("thread-{}-{name}", self.comment_id).into())
    }
}

impl RenderOnce for CommentThread {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let board = self.board.read(cx);
        let unfolded = board.thread_is_unfolded(&self.comment_id);
        let composer = self
            .composer
            .clone()
            .filter(|_| board.replying_to() == Some(self.comment_id.as_str()));
        let progress = ease_control(
            (self.child_id("unfold"), "progress"),
            if unfolded { 1. } else { 0. },
            window,
            cx,
        );
        if self.label.is_none() && progress == 0. {
            return div();
        }
        let toggle = self.label.clone().map(|label| {
            toggle(
                self.child_id("toggle"),
                label,
                progress,
                &self.board,
                &self.comment_id,
            )
        });
        // The place of the replies stays, empty while folded, so that it knows how high it is
        // from the first frame it unfolds.
        let replies = if unfolded || progress > 0. {
            replies(
                &self.board,
                &self.comment_id,
                (composer, self.in_view.as_ref()),
                cx,
            )
            .opacity(progress)
            .into_any_element()
        } else {
            div().into_any_element()
        };
        let place = Collapse::new(self.child_id("replies"), replies).folded(1. - progress);
        v_flex().mt(px(4.)).children(toggle).child(place)
    }
}

/// "N replies" with a chevron turned as far as the thread is `unfolded_by`: a click unfolds the
/// thread of the Comment `comment_id` or folds it away.
fn toggle(
    id: ElementId,
    label: SharedString,
    unfolded_by: f32,
    board: &Entity<Board>,
    comment_id: &str,
) -> HoverSurface {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    let chevron = Icon::new(IconName::ChevronDown)
        .size(px(CHEVRON_SIZE))
        .rotate(radians(-FRAC_PI_2 * (1. - unfolded_by)));
    HoverSurface::new(id, px(RADIUS_ROW))
        .foreground(rgb(colors().muted))
        .flex()
        .flex_none()
        .self_start()
        .items_center()
        .gap(px(2.))
        .h(px(TOGGLE_HEIGHT))
        // The label lines up with the text of the Comment; its fill reaches past it.
        .ml(px(-TOGGLE_PADDING_X))
        .px(px(TOGGLE_PADDING_X))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.toggle_thread(&comment_id, cx));
        })
        .child(label)
        .child(chevron)
}

/// The replies of the Comment `comment_id`, as far as they are loaded, indented past a hairline,
/// and the `composer` of a reply under them while the user replies; the one `in_view` asks
/// for is brought into view. Each state fades in over the last.
fn replies(
    board: &Entity<Board>,
    comment_id: &str,
    (composer, in_view): (Option<Entity<CommentComposer>>, Option<&CommentAnchor>),
    cx: &App,
) -> Div {
    let state_id = |state: &str| ElementId::Name(format!("thread-{comment_id}-{state}").into());
    let content = match board.read(cx).thread(comment_id) {
        None | Some(ThreadState::Loading) => {
            fade_in(skeleton(), state_id("loading")).into_any_element()
        }
        Some(ThreadState::Failed(error)) => fade_in(
            failure(board, comment_id, replies_failure_message(error)),
            state_id("failed"),
        )
        .into_any_element(),
        Some(ThreadState::Loaded(replies)) if replies.is_empty() && composer.is_some() => {
            div().into_any_element()
        }
        Some(ThreadState::Loaded(replies)) if replies.is_empty() => fade_in(
            div().text_color(rgb(colors().muted)).child("No replies"),
            state_id("none"),
        )
        .into_any_element(),
        Some(ThreadState::Loaded(replies)) => fade_in(
            reply_rows(
                replies,
                board,
                (
                    board.read(cx).authorized_user(),
                    board.read(cx).user_groups(),
                ),
                in_view,
            ),
            state_id("loaded"),
        )
        .into_any_element(),
    };
    div().pt(px(THREAD_GAP)).child(
        div()
            .pl(px(THREAD_INDENT))
            .border_l_1()
            .border_color(rgb(colors().border_soft))
            .child(content)
            .children(composer.map(|composer| {
                fade_in(
                    div().pt(px(THREAD_GAP)).child(composer),
                    state_id("composer"),
                )
            })),
    )
}

/// The replies, oldest first, drawn like Comments as `me`, the Authorized User, who belongs to
/// the User groups beside, sees them. They offer no menu: deleting a reply is not offered from
/// the app. The one `in_view` asks for is brought into view.
fn reply_rows(
    replies: &[Comment],
    board: &Entity<Board>,
    me: (&User, &[UserGroup]),
    in_view: Option<&CommentAnchor>,
) -> Div {
    let rows: Vec<AnyElement> = replies
        .iter()
        .map(|reply| {
            CommentRow::new(reply, board, me, THREAD_GAP)
                .without_menu()
                .in_view(in_view)
                .into_any_element()
        })
        .collect();
    // Each reply holds the gap under it; the last gap is taken back.
    v_flex().mb(px(-THREAD_GAP)).children(rows)
}

/// Stands where a reply will, laid out like one.
fn skeleton() -> Div {
    h_flex()
        .items_start()
        .gap(px(10.))
        .child(
            Skeleton::new()
                .size(px(SKELETON_AVATAR_SIDE))
                .rounded_full(),
        )
        .child(
            v_flex()
                .flex_1()
                .gap(px(8.))
                .pt(px(2.))
                .child(Skeleton::new().w(relative(0.3)).h(px(12.)))
                .child(Skeleton::new().w(relative(0.7)).h(px(12.))),
        )
}

/// Why the replies of the Comment `comment_id` could not load, in a sunken well, and a way to
/// try again.
fn failure(board: &Entity<Board>, comment_id: &str, message: SharedString) -> WarningRow {
    let (board, comment_id) = (board.clone(), comment_id.to_owned());
    let retry = HoverSurface::new(
        ElementId::Name(format!("thread-{comment_id}-retry").into()),
        px(RADIUS_ROW),
    )
    .foreground(rgb(colors().text_secondary))
    .flex()
    .flex_none()
    .items_center()
    .h(px(RETRY_HEIGHT))
    .px(px(8.))
    .text_size(px(SMALL_TEXT_SIZE))
    .font_weight(FontWeight::MEDIUM)
    .on_click(move |_, _, cx| {
        board.update(cx, |board, cx| board.reload_thread(&comment_id, cx));
    })
    .child("Try again");
    WarningRow::new(
        div()
            .text_color(rgb(colors().text_secondary))
            .child(message),
    )
    .action(retry)
    .bg(rgb(colors().well))
}
