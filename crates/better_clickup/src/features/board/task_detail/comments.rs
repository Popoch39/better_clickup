//! The Comments of the Task the drawer or the sheet shows: a skeleton while they load, why they
//! could not load and a way to try again, or the Comments oldest first. They load on their own,
//! so the rest of the drawer or the sheet never waits for them.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, relative, rgb,
};

use super::comment_row::CommentRow;
use crate::components::{HoverSurface, Skeleton, WarningRow};
use crate::features::board::state::{Board, CommentsState};
use crate::format::comments_failure_message;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TITLE_SIZE: f32 = 15.;
/// The space between two Comments.
const COMMENT_GAP: f32 = 14.;
const AVATAR_SIDE: f32 = 28.;
/// How many Comments the skeleton stands for, and the widths of their two lines.
const SKELETON_LINES: [(f32, f32); 2] = [(0.35, 0.9), (0.3, 0.6)];
const RETRY_HEIGHT: f32 = 28.;

/// The Comments under a title of their own, as the drawer shows them.
#[derive(IntoElement)]
pub struct CommentsSection {
    board: Entity<Board>,
}

impl CommentsSection {
    pub fn new(board: &Entity<Board>) -> Self {
        Self {
            board: board.clone(),
        }
    }
}

impl RenderOnce for CommentsSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let title = div()
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(TITLE_SIZE))
            .child("Comments");
        v_flex()
            .gap(px(12.))
            .child(title)
            .child(comment_list(&self.board, cx))
    }
}

/// The Comments of the selected Task as far as they are loaded, without a title. Each state
/// fades in over the last.
pub fn comment_list(board: &Entity<Board>, cx: &App) -> AnyElement {
    match board.read(cx).comments() {
        CommentsState::Loading => fade_in(skeleton(), "comments-loading").into_any_element(),
        CommentsState::Failed(error) => fade_in(
            failure(board, comments_failure_message(error)),
            "comments-failed",
        )
        .into_any_element(),
        CommentsState::Loaded(comments) if comments.is_empty() => fade_in(
            div()
                .text_color(rgb(colors().muted))
                .child("No comments yet"),
            "comments-none",
        )
        .into_any_element(),
        CommentsState::Loaded(comments) => {
            let author_id = &board.read(cx).authorized_user().id;
            // Each Comment holds the gap under it, so that it folds away with a deleted one; the
            // last gap is taken back.
            let rows = comments.iter().map(|comment| {
                let own = comment.author.id == *author_id;
                CommentRow::new(comment, board, own, COMMENT_GAP)
            });
            fade_in(
                v_flex().mb(px(-COMMENT_GAP)).children(rows),
                "comments-loaded",
            )
            .into_any_element()
        }
    }
}

/// Stands where the Comments will, laid out like them.
fn skeleton() -> Div {
    v_flex()
        .gap(px(COMMENT_GAP))
        .children(SKELETON_LINES.iter().map(|(byline, text)| {
            h_flex()
                .items_start()
                .gap(px(10.))
                .child(Skeleton::new().size(px(AVATAR_SIDE)).rounded_full())
                .child(
                    v_flex()
                        .flex_1()
                        .gap(px(8.))
                        .pt(px(2.))
                        .child(Skeleton::new().w(relative(*byline)).h(px(12.)))
                        .child(Skeleton::new().w(relative(*text)).h(px(12.))),
                )
        }))
}

/// Why the Comments could not load, in a sunken well like the description's, and a way to try
/// again.
fn failure(board: &Entity<Board>, message: SharedString) -> WarningRow {
    let board = board.clone();
    let retry = HoverSurface::new("comments-retry", px(RADIUS_ROW))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .h(px(RETRY_HEIGHT))
        .px(px(8.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| board.update(cx, |board, cx| board.reload_comments(cx)))
        .child("Try again");
    WarningRow::new(
        div()
            .text_color(rgb(colors().text_secondary))
            .child(message),
    )
    .action(retry)
    .bg(rgb(colors().well))
}
