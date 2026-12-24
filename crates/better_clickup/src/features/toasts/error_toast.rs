//! A toast that tells an error: why ClickUp refused to create a Task, a move or another change
//! of a Task or of its Comments, why a file was not attached, or that a Task asked for is no longer
//! in the List. A dark pill with a warning sign, the title and the message under it, and a close
//! button.

use std::io::ErrorKind;

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use super::pill::{ToastFrame, close_button, toast_pill};
use super::state::{ToastId, Toasts};
use crate::components::WarningRow;
use crate::features::board::{AttachFailure, Notice, Removal};
use crate::format::{
    archive_failure_message, attach_failure_message, bulk_change_failure_message,
    change_failure_message, comment_delete_failure_message, comment_edit_failure_message,
    comment_post_failure_message, create_failure_message, delete_failure_message,
    move_failure_message, reply_post_failure_message,
};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// Names an error toast for the tests.
pub(super) const TOAST_SELECTOR: &str = "error-toast";

/// What a toast says: its title, then a message under it when it has one.
#[derive(Clone)]
pub(super) struct ToastText {
    pub(super) title: SharedString,
    pub(super) message: Option<SharedString>,
}

#[derive(IntoElement)]
pub(super) struct ErrorToast {
    id: ToastId,
    text: ToastText,
    toasts: Entity<Toasts>,
    frame: ToastFrame,
}

impl ErrorToast {
    /// The toast `id` of `toasts`, telling `text`, drawn as `frame` has it.
    pub(super) fn new(
        id: ToastId,
        text: ToastText,
        toasts: &Entity<Toasts>,
        frame: ToastFrame,
    ) -> Self {
        Self {
            id,
            text,
            toasts: toasts.clone(),
            frame,
        }
    }
}

impl RenderOnce for ErrorToast {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let row = WarningRow::new(text(self.text))
            .action(close_button(self.id, &self.toasts))
            .debug_selector(|| TOAST_SELECTOR.to_owned());
        toast_pill(row, self.frame)
    }
}

/// The title of a toast over its message, in the colours laid on ink.
fn text(text: ToastText) -> gpui_kit::Div {
    v_flex()
        .gap(px(2.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors().on_ink_panel))
                .truncate()
                .child(text.title),
        )
        .children(text.message.map(|message| {
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().on_ink_muted))
                .child(message)
        }))
}

/// What `notice` says.
pub(super) fn notice_text(notice: &Notice) -> ToastText {
    let (title, message): (SharedString, Option<SharedString>) = match notice {
        Notice::MoveRefused { task_name, error } => (
            format!("Could not move \u{201c}{task_name}\u{201d}").into(),
            Some(move_failure_message(error)),
        ),
        Notice::ChangeRefused { task_name, error } => (
            format!("Could not change \u{201c}{task_name}\u{201d}").into(),
            Some(change_failure_message(error)),
        ),
        Notice::BulkChangeRefused {
            failed,
            total,
            undoing,
            error,
        } => (
            bulk_refusal_title(*failed, *total, *undoing).into(),
            Some(bulk_change_failure_message(error)),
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
        Notice::FileNotAttached { file_name, failure } => (
            format!("Could not attach \u{201c}{file_name}\u{201d}").into(),
            Some(match failure {
                AttachFailure::Unreadable(error) => unreadable_message(error).into(),
                AttachFailure::Refused(error) => attach_failure_message(error),
            }),
        ),
        Notice::FileDialogUnavailable => (
            "Could not open the file dialog".into(),
            Some("Drop the files on the Task instead, or paste them.".into()),
        ),
        Notice::TaskGone { list_name } => (
            format!("This Task is no longer in {list_name}").into(),
            None,
        ),
    };
    ToastText { title, message }
}

/// Why a file to attach could not be read, as far as the user can do something about it.
fn unreadable_message(error: &std::io::Error) -> &'static str {
    match error.kind() {
        ErrorKind::IsADirectory => "ClickUp takes files, not folders.",
        ErrorKind::NotFound => "This file no longer exists.",
        _ => "This file could not be read.",
    }
}

/// "Could not change 2 of 5 tasks", or "Could not undo the change of 2 of 5 tasks" when
/// `undoing`.
fn bulk_refusal_title(failed: usize, total: usize, undoing: bool) -> String {
    let what = if undoing {
        "undo the change of"
    } else {
        "change"
    };
    format!("Could not {what} {failed} of {total} tasks")
}

#[cfg(test)]
mod tests {
    use clickup::Error;

    use super::notice_text;
    use crate::features::board::Notice;

    #[test]
    fn a_task_gone_is_told_with_the_name_of_its_list_and_no_message() {
        let notice = Notice::TaskGone {
            list_name: "Sprint 14".to_owned(),
        };

        let text = notice_text(&notice);

        assert_eq!(text.title.as_ref(), "This Task is no longer in Sprint 14");
        assert_eq!(text.message, None);
    }

    #[test]
    fn a_partly_refused_bulk_change_is_told_with_how_many_tasks_failed() {
        let notice = Notice::BulkChangeRefused {
            failed: 2,
            total: 5,
            undoing: false,
            error: Error::Unauthorized,
        };

        let text = notice_text(&notice);

        assert_eq!(text.title.as_ref(), "Could not change 2 of 5 tasks");
        assert_eq!(
            text.message.as_deref(),
            Some("ClickUp denied changing these Tasks.")
        );
    }

    #[test]
    fn a_partly_refused_undo_of_a_bulk_change_is_told_as_an_undo() {
        let notice = Notice::BulkChangeRefused {
            failed: 1,
            total: 3,
            undoing: true,
            error: Error::Unauthorized,
        };

        let text = notice_text(&notice);

        assert_eq!(
            text.title.as_ref(),
            "Could not undo the change of 1 of 3 tasks"
        );
    }

    #[test]
    fn a_refused_move_is_told_with_the_name_of_its_task_and_why() {
        let notice = Notice::MoveRefused {
            task_name: "Fix login".to_owned(),
            error: Error::Unauthorized,
        };

        let text = notice_text(&notice);

        assert_eq!(
            text.title.as_ref(),
            "Could not move \u{201c}Fix login\u{201d}"
        );
        assert_eq!(
            text.message.as_deref(),
            Some("ClickUp denied moving this Task.")
        );
    }
}
