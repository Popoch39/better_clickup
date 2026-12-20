//! The Undo toasts of the Comments deleted. A Comment leaves its Task at once, but ClickUp is
//! asked to delete it only once its Undo toast closes (ADR 0011), so undoing it sends nothing;
//! until ClickUp answers, a read of the Comments keeps it away.

use clickup::Error;
use gpui_kit::{Context, Task};

use super::{ToastContent, Toasts, ask_clickup};
use crate::features::board::Notice;
use crate::features::toasts::comment_deletion::CommentDeletion;

/// The deletion of a Comment sent to ClickUp, kept until ClickUp answers it.
pub(super) struct SentCommentDeletion {
    deletion: CommentDeletion,
    _request: Task<()>,
}

impl ToastContent {
    /// The Comment the toast can bring back, when it is the Undo toast of a Comment deletion.
    fn comment_deletion(&self) -> Option<&CommentDeletion> {
        match self {
            Self::CommentDeletion(deletion) => Some(deletion),
            _ => None,
        }
    }
}

impl Toasts {
    /// Shows the Undo toast of `deletion`, a Comment just taken off its Task, in front of the
    /// stack. ClickUp is asked to delete the Comment once its toast closes.
    pub fn show_comment_deletion(&mut self, deletion: CommentDeletion, cx: &mut Context<Self>) {
        self.push(ToastContent::CommentDeletion(Box::new(deletion)), cx);
    }

    /// Whether the Comment `comment_id` was taken off its Task and ClickUp has not deleted it
    /// yet: a read of the Comments keeps it away.
    pub fn is_deleting_comment(&self, comment_id: &str) -> bool {
        let shown = self
            .toasts
            .iter()
            .filter_map(|toast| toast.content.comment_deletion());
        let sent = self.sent_comments.iter().map(|sent| &sent.deletion);
        shown
            .chain(sent)
            .any(|deletion| deletion.comment().id == comment_id)
    }

    /// Asks ClickUp to delete the Comment of `deletion`, and keeps it until ClickUp answers.
    pub(super) fn send_comment_deletion(
        &mut self,
        deletion: CommentDeletion,
        cx: &mut Context<Self>,
    ) {
        let client = deletion.client();
        let comment_id = deletion.comment().id.clone();
        let request = ask_clickup(
            comment_id.clone(),
            async move { client.delete_comment(&comment_id).await },
            Self::finish_comment_deletion,
            cx,
        );
        self.sent_comments.push(SentCommentDeletion {
            deletion,
            _request: request,
        });
    }

    /// Takes in ClickUp's answer to the deletion of the Comment `comment_id`: it stays away once
    /// deleted, and comes back with an error toast when ClickUp refused.
    pub(crate) fn finish_comment_deletion(
        &mut self,
        comment_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self
            .sent_comments
            .iter()
            .position(|sent| sent.deletion.comment().id == comment_id)
        else {
            return;
        };
        let sent = self.sent_comments.remove(place);
        let refused = result.is_err();
        if let Err(error) = result {
            self.show_error(Notice::CommentNotDeleted { error }, cx);
        }
        cx.emit(sent.deletion.ended(refused));
        self.tell_answered();
    }
}

/// The ids of the Comments whose deletion was sent to ClickUp and not answered yet, for the tests
/// of what sends one.
#[cfg(test)]
pub(crate) fn sent_comment_deletions(cx: &mut gpui_kit::App) -> Vec<String> {
    let toasts = Toasts::global(cx);
    let toasts = toasts.read(cx);
    toasts
        .sent_comments
        .iter()
        .map(|sent| sent.deletion.comment().id.clone())
        .collect()
}
