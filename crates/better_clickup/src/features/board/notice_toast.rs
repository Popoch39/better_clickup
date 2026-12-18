//! The notice of the board, floating above the dock until it is closed or hides by itself: that
//! a move or a change ClickUp refused was rolled back, or that a Task asked for is no longer in
//! the List.

use gpui_kit::base::Presence;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, px, rgb,
};

use super::dock::DOCK_REACH;
use super::state::{Board, Notice, Removal};
use crate::components::{CloseButton, WarningRow};
use crate::format::{
    archive_failure_message, change_failure_message, comment_delete_failure_message,
    comment_edit_failure_message, comment_post_failure_message, create_failure_message,
    delete_failure_message, move_failure_message, reply_post_failure_message,
};
use crate::theme::metrics::{SHELL_GAP, lifted_shadow};
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// How far above the bottom of the Board view the notice floats: over the dock, with the gap of
/// the shell between them.
const BOTTOM: f32 = DOCK_REACH + SHELL_GAP;
const MAX_WIDTH: f32 = 440.;
const CLOSE_SIDE: f32 = 28.;
const CLOSE_ICON_SIZE: f32 = 14.;
/// How far below its place the notice starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

#[derive(IntoElement)]
pub struct NoticeToast {
    board: Entity<Board>,
    /// How far the notice is slid sideways from the centre, with the dock it floats over.
    shift: f32,
}

impl NoticeToast {
    pub fn new(board: &Entity<Board>) -> Self {
        Self {
            board: board.clone(),
            shift: 0.,
        }
    }

    /// Slides the notice sideways by `shift` logical pixels, left when negative, to stay over
    /// the dock.
    pub fn shift(mut self, shift: f32) -> Self {
        self.shift = shift;
        self
    }
}

impl RenderOnce for NoticeToast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let last = self.board.read(cx).notice();
        let shown = last.is_some_and(|last| last.shown);
        let text = last.map(|last| notice_text(&last.notice));
        let presence = Presence::new("board-notice", shown)
            .transition(motion::eased(CONTROL))
            .sample(window, cx);
        // Spans the Board view to centre the notice; only the notice takes the pointer.
        let layer = h_flex()
            .absolute()
            .left(px(self.shift))
            .right(px(-self.shift))
            .bottom(px(BOTTOM))
            .justify_center();
        match text.filter(|_| presence.should_render()) {
            Some((title, message)) => {
                layer.child(toast(&self.board, title, message, presence.progress))
            }
            None => layer,
        }
    }
}

/// What `notice` says: its title, then a message under it when it has one.
fn notice_text(notice: &Notice) -> (SharedString, Option<SharedString>) {
    match notice {
        Notice::MoveRefused { task_name, error } => (
            format!("Could not move \u{201c}{task_name}\u{201d}").into(),
            Some(move_failure_message(error)),
        ),
        Notice::ChangeRefused { task_name, error } => (
            format!("Could not change \u{201c}{task_name}\u{201d}").into(),
            Some(change_failure_message(error)),
        ),
        Notice::TaskNotCreated { task_name, error } => (
            format!("Could not create \u{201c}{task_name}\u{201d}").into(),
            Some(create_failure_message(error)),
        ),
        Notice::TaskNotRemoved {
            task_name,
            removal: Removal::Archive,
            error,
        } => (
            format!("Could not archive \u{201c}{task_name}\u{201d}").into(),
            Some(archive_failure_message(error)),
        ),
        Notice::TaskNotRemoved {
            task_name,
            removal: Removal::Delete,
            error,
        } => (
            format!("Could not delete \u{201c}{task_name}\u{201d}").into(),
            Some(delete_failure_message(error)),
        ),
        Notice::CommentNotPosted { error } => (
            "Your Comment was not posted".into(),
            Some(comment_post_failure_message(error)),
        ),
        Notice::ReplyNotPosted { error } => (
            "Your reply was not posted".into(),
            Some(reply_post_failure_message(error)),
        ),
        Notice::CommentNotDeleted { error } => (
            "The Comment was not deleted".into(),
            Some(comment_delete_failure_message(error)),
        ),
        Notice::CommentNotEdited { error } => (
            "Your edit was not saved".into(),
            Some(comment_edit_failure_message(error)),
        ),
        Notice::TaskGone { list_name } => (
            format!("This Task is no longer in {list_name}").into(),
            None,
        ),
    }
}

/// The notice itself, faded in and risen by `progress` from 0 to 1.
fn toast(
    board: &Entity<Board>,
    title: SharedString,
    message: Option<SharedString>,
    progress: f32,
) -> AnyElement {
    let board = board.clone();
    let close = CloseButton::new("board-notice-close", px(CLOSE_SIDE), px(CLOSE_ICON_SIZE))
        .foreground(rgb(colors().muted))
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.dismiss_notice(cx));
        });
    let text = v_flex()
        .gap(px(2.))
        .pt(px(4.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors().ink))
                .truncate()
                .child(title),
        )
        .children(message.map(|message| {
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .child(message)
        }));
    WarningRow::new(text)
        .top_aligned()
        .action(close)
        .relative()
        .top(px(RISE * (1. - progress)))
        .opacity(progress)
        .max_w(px(MAX_WIDTH))
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .shadow(lifted_shadow(1.))
        // The board under the notice takes no pointer through it.
        .occlude()
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use clickup::Error;

    use super::notice_text;
    use crate::features::board::state::Notice;

    #[test]
    fn a_task_gone_is_told_with_the_name_of_its_list_and_no_message() {
        let notice = Notice::TaskGone {
            list_name: "Sprint 14".to_owned(),
        };

        let (title, message) = notice_text(&notice);

        assert_eq!(title.as_ref(), "This Task is no longer in Sprint 14");
        assert_eq!(message, None);
    }

    #[test]
    fn a_refused_move_is_told_with_the_name_of_its_task_and_why() {
        let notice = Notice::MoveRefused {
            task_name: "Fix login".to_owned(),
            error: Error::Unauthorized,
        };

        let (title, message) = notice_text(&notice);

        assert_eq!(title.as_ref(), "Could not move \u{201c}Fix login\u{201d}");
        assert_eq!(message.as_deref(), Some("ClickUp denied moving this Task."));
    }
}
