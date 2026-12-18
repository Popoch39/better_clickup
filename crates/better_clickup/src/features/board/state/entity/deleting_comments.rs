//! Deleting a Comment of the open Task: it folds away at once, and the deletion waits for its
//! Undo toast to close before ClickUp is asked (ADR 0011). The Comment unfolds back in its place
//! when the deletion is undone, or refused by ClickUp, with a notice.

use std::sync::Arc;

use clickup::Comment;
use gpui_kit::{App, Context, Entity};

use super::Board;
use crate::features::toasts::{CommentDeletion, CommentDeletionEnded, Toasts};

impl Board {
    /// Deletes the Comment `comment_id` of the selected Task: it folds away at once, and an Undo
    /// toast shows, which asks ClickUp to delete it once it closes.
    pub fn delete_comment(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        let Some((task_id, comment)) = self.selection.start_delete(comment_id) else {
            return;
        };
        let client = Arc::clone(&self.client);
        let deletion = CommentDeletion::new(&self.list.id, &task_id, comment, client);
        self.toasts
            .update(cx, |toasts, cx| toasts.show_comment_deletion(deletion, cx));
        cx.notify();
    }

    /// Takes in that the deletion of a Comment of a Task of this List is over: it leaves once
    /// ClickUp deleted it, and unfolds back in its place when undone or refused.
    pub(super) fn take_in_comment_deletion_end(
        &mut self,
        _: Entity<Toasts>,
        ended: &CommentDeletionEnded,
        cx: &mut Context<Self>,
    ) {
        if ended.list_id != self.list.id {
            return;
        }
        self.selection
            .finish_delete(&ended.task_id, &ended.comment, !ended.restored);
        cx.notify();
    }

    /// Leaves out of `comments`, as ClickUp lists them, those waiting for their Undo toast to
    /// close.
    pub(super) fn without_comments_deleting(&self, comments: &mut Vec<Comment>, cx: &App) {
        let toasts = self.toasts.read(cx);
        comments.retain(|comment| !toasts.is_deleting_comment(&comment.id));
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Comment, Error, NewestComments};
    use gpui_kit::{Entity, TestAppContext};

    use super::super::Board;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::loaded_board;
    use crate::features::board::state::notice::Notice;
    use crate::features::board::state::task_selection::CommentsState;
    use crate::features::toasts::{
        Toasts, newest_notice, newest_undo_toast, sent_comment_deletions,
    };

    /// The Comment `id` of the Authorized User, written `minute` minutes into the epoch.
    fn own_comment(id: &str, minute: u64) -> Comment {
        Comment {
            id: id.to_owned(),
            author: user("183", "Maya Chen"),
            date: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(minute * 60)),
            text: format!("Comment {id}"),
            reply_count: 0,
            images: Vec::new(),
        }
    }

    /// "c1" then "c2", the Comments of the Task "a" as ClickUp lists them.
    fn c1_and_c2() -> Vec<Comment> {
        vec![own_comment("c1", 1), own_comment("c2", 2)]
    }

    /// Answers the read of the Comments of the selected Task of `board` with `comments`.
    fn answer(board: &Entity<Board>, comments: Vec<Comment>, cx: &mut TestAppContext) {
        let newest = NewestComments {
            comments,
            older: None,
        };
        board.update(cx, |board, cx| board.finish_comments(Ok(newest), cx));
    }

    /// A board whose Task "a" is open, with the Comments "c1" and "c2" loaded.
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 1.)],
        };
        let board = loaded_board(cx, content);
        board.update(cx, |board, cx| board.select_task("a", cx));
        answer(&board, c1_and_c2(), cx);
        board
    }

    /// The ids of the Comments `board` shows.
    fn shown(board: &Entity<Board>, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| match board.comments() {
            CommentsState::Loaded(comments) => {
                comments.iter().map(|comment| comment.id.clone()).collect()
            }
            _ => Vec::new(),
        })
    }

    fn folding(board: &Entity<Board>, comment_id: &str, cx: &TestAppContext) -> bool {
        board.read_with(cx, |board, _| board.comment_is_deleting(comment_id))
    }

    fn toasts(cx: &mut TestAppContext) -> Entity<Toasts> {
        cx.update(Toasts::global)
    }

    /// Closes the newest Undo toast of the app, as its close button does.
    fn close_undo_toast(cx: &mut TestAppContext) {
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts(cx).update(cx, |toasts, cx| toasts.dismiss(id, cx));
    }

    /// Undoes the newest Undo toast of the app, as its Undo button does.
    fn undo(cx: &mut TestAppContext) {
        let id = cx.update(newest_undo_toast).expect("an Undo toast shows");
        toasts(cx).update(cx, |toasts, cx| toasts.undo(id, cx));
    }

    /// Answers the deletion of the Comment `comment_id`, sent once its toast closed, with
    /// `result`.
    fn answer_deletion(comment_id: &str, result: Result<(), Error>, cx: &mut TestAppContext) {
        toasts(cx).update(cx, |toasts, cx| {
            toasts.finish_comment_deletion(comment_id, result, cx);
        });
    }

    #[test]
    fn a_deleted_comment_folds_away_under_an_undo_toast() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));

        assert!(folding(&board, "c1", &cx));
        assert!(cx.update(newest_undo_toast).is_some());
    }

    #[test]
    fn a_comment_deletion_is_not_sent_while_its_undo_toast_shows() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));

        assert!(cx.update(sent_comment_deletions).is_empty());
    }

    #[test]
    fn a_comment_deletion_is_sent_once_its_undo_toast_closes() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));

        close_undo_toast(&mut cx);

        assert_eq!(cx.update(sent_comment_deletions), ["c1"]);
    }

    #[test]
    fn a_comment_leaves_once_clickup_deleted_it() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));
        close_undo_toast(&mut cx);

        answer_deletion("c1", Ok(()), &mut cx);

        assert_eq!(shown(&board, &cx), ["c2"]);
    }

    #[test]
    fn an_undone_comment_deletion_unfolds_the_comment_in_place() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));

        undo(&mut cx);

        assert_eq!(shown(&board, &cx), ["c1", "c2"]);
        assert!(!folding(&board, "c1", &cx));
        assert!(cx.update(sent_comment_deletions).is_empty());
    }

    #[test]
    fn a_read_of_the_comments_keeps_a_comment_waiting_to_be_deleted_hidden() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));

        board.update(&mut cx, |board, cx| board.reload_comments(cx));
        answer(&board, c1_and_c2(), &mut cx);

        assert_eq!(shown(&board, &cx), ["c2"]);
    }

    #[test]
    fn a_new_board_keeps_a_comment_waiting_to_be_deleted_hidden() {
        let mut cx = TestAppContext::single();
        let first = board(&mut cx);
        first.update(&mut cx, |board, cx| board.delete_comment("c1", cx));
        drop(first);

        let reopened = board(&mut cx);

        assert_eq!(shown(&reopened, &cx), ["c2"]);
    }

    #[test]
    fn a_comment_undone_after_a_read_comes_back_in_place() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));
        board.update(&mut cx, |board, cx| board.reload_comments(cx));
        answer(&board, c1_and_c2(), &mut cx);

        undo(&mut cx);

        assert_eq!(shown(&board, &cx), ["c1", "c2"]);
    }

    #[test]
    fn a_comment_deletion_clickup_refuses_brings_the_comment_back_with_a_notice() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        board.update(&mut cx, |board, cx| board.delete_comment("c1", cx));
        close_undo_toast(&mut cx);

        answer_deletion("c1", Err(Error::Unauthorized), &mut cx);

        assert_eq!(shown(&board, &cx), ["c1", "c2"]);
        assert!(!folding(&board, "c1", &cx));
        let noticed = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(notice, Some(Notice::CommentNotDeleted { .. }))
            })
        });
        assert!(noticed);
    }
}
