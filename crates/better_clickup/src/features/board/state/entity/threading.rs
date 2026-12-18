//! How the Board unfolds the thread of a Comment of the selected Task and reads its replies.

use std::sync::Arc;

use clickup::{Comment, Error};
use gpui_kit::Context;

use super::Board;
use crate::features::board::state::Refreshed;
use crate::features::board::state::threads::ThreadState;
use crate::services::RuntimeBridge;

impl Board {
    /// Whether the thread of the Comment `comment_id` is unfolded under it.
    pub fn thread_is_unfolded(&self, comment_id: &str) -> bool {
        self.threads.is_unfolded(comment_id)
    }

    /// The replies of the Comment `comment_id`, once its thread has unfolded.
    pub fn thread(&self, comment_id: &str) -> Option<&ThreadState> {
        self.threads.replies(comment_id)
    }

    /// Unfolds the thread of the Comment `comment_id` and reads its replies, or folds it away.
    pub fn toggle_thread(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        if self.threads.toggle(comment_id) {
            self.read_replies(comment_id, cx);
        }
        Self::redraw_drawer(cx);
    }

    /// Reads again the replies of the Comment `comment_id`, after they failed to load.
    pub fn reload_thread(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        if self.threads.retry(comment_id) {
            self.read_replies(comment_id, cx);
            Self::redraw_drawer(cx);
        }
    }

    /// Forgets the threads of the Task shown before, and stops reading their replies.
    pub(super) fn forget_threads(&mut self) {
        self.threads.forget();
        self.thread_reads.clear();
    }

    fn read_replies(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        let client = Arc::clone(&self.client);
        let (read_id, answer_id) = (comment_id.to_owned(), comment_id.to_owned());
        let read = RuntimeBridge::load(
            async move { client.comment_replies(&read_id).await },
            move |board: &mut Self, result, cx| board.finish_replies(&answer_id, result, cx),
            cx,
        );
        self.thread_reads.insert(comment_id.to_owned(), read);
    }

    fn finish_replies(
        &mut self,
        comment_id: &str,
        result: Result<Vec<Comment>, Error>,
        cx: &mut Context<Self>,
    ) {
        self.thread_reads.remove(comment_id);
        if let Err(error) = &result {
            Self::take_in_failure(error, cx);
        }
        self.threads.finish(comment_id, result);
        Self::redraw_drawer(cx);
    }

    /// Tells the drawer or the sheet, alone among the views of the board, to draw again.
    fn redraw_drawer(cx: &mut Context<Self>) {
        cx.emit(Refreshed {
            drawer: true,
            ..Refreshed::default()
        });
    }
}
