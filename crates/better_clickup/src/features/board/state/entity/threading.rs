//! How the Board unfolds the thread of a Comment of the selected Task, reads its replies, and
//! posts the replies the user writes in it. A reply shows at once, sending, and counts on its
//! Comment; ClickUp refusing it takes it away, with a notice.

use std::sync::Arc;
use std::time::SystemTime;

use clickup::{Comment, CommentBody, Error, PostedComment};
use gpui_kit::{Context, EventEmitter};

use super::Board;
use crate::features::board::state::Refreshed;
use crate::features::board::state::notice::Notice;
use crate::features::board::state::threads::ThreadState;
use crate::services::RuntimeBridge;

/// That the user started replying in the thread of the Comment `comment_id`, so that its
/// composer takes the keyboard.
#[derive(Debug, Clone)]
pub struct ReplyStarted {
    pub comment_id: String,
}

impl EventEmitter<ReplyStarted> for Board {}

/// That ClickUp refused the reply `body` posted under the Comment `comment_id`, so that the
/// composer can give it back to edit.
#[derive(Debug, Clone)]
pub struct ReplyNotPosted {
    pub comment_id: String,
    pub body: CommentBody,
}

impl EventEmitter<ReplyNotPosted> for Board {}

/// A reply sent to ClickUp: under which Comment, its local id meanwhile, and its body.
struct PostedReply {
    comment_id: String,
    local_id: String,
    body: CommentBody,
}

impl Board {
    /// Unfolds the thread of the Comment `comment_id` and reads its replies, unless it is
    /// unfolded already.
    pub(super) fn unfold_thread(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        if !self.threads.is_unfolded(comment_id) {
            self.toggle_thread(comment_id, cx);
        }
    }

    /// Whether the thread of the Comment `comment_id` is unfolded under it.
    pub fn thread_is_unfolded(&self, comment_id: &str) -> bool {
        self.threads.is_unfolded(comment_id)
    }

    /// The ids of the Comments whose thread is unfolded under them.
    pub fn unfolded_threads(&self) -> impl Iterator<Item = &str> {
        self.threads.unfolded()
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

    /// The id of the Comment whose thread the user is replying in, its composer open.
    pub fn replying_to(&self) -> Option<&str> {
        self.threads.replying_to()
    }

    /// Whether the reply `reply_id` was posted here and ClickUp has not answered yet.
    pub fn reply_is_sending(&self, reply_id: &str) -> bool {
        self.threads.reply_is_sending(reply_id)
    }

    /// Whether a reply can be posted in the thread replied in: its replies are loaded.
    pub fn can_reply(&self) -> bool {
        self.replying_to().is_some_and(|comment_id| {
            matches!(self.thread(comment_id), Some(ThreadState::Loaded(_)))
        })
    }

    /// Opens the composer at the end of the thread of the Comment `comment_id`, unfolding the
    /// thread and reading its replies when it was folded.
    pub fn reply_to(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        if self.threads.reply_to(comment_id) {
            self.read_replies(comment_id, cx);
        }
        cx.emit(ReplyStarted {
            comment_id: comment_id.to_owned(),
        });
        Self::redraw_drawer(cx);
    }

    /// Closes the composer of the thread replied in, leaving the thread unfolded.
    pub fn stop_replying(&mut self, cx: &mut Context<Self>) {
        if self.threads.stop_replying() {
            Self::redraw_drawer(cx);
        }
    }

    /// Posts `body` as a reply in the thread replied in, with its Mentions: it shows at once at
    /// its end, sending, and counts on its Comment while ClickUp takes it. Returns whether it was
    /// posted: not blank text, nor while the replies are not loaded.
    pub fn post_reply(&mut self, body: &CommentBody, cx: &mut Context<Self>) -> bool {
        let body = body.trimmed();
        let Some(comment_id) = self.threads.replying_to().map(str::to_owned) else {
            return false;
        };
        if body.is_blank() {
            return false;
        }
        let Some(local_id) =
            self.threads
                .post_reply(&comment_id, &self.authorized_user, &body, SystemTime::now())
        else {
            return false;
        };
        self.selection.count_reply(&comment_id);
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let (posted_under, sent) = (comment_id.clone(), body.clone());
        let reply = PostedReply {
            comment_id,
            local_id,
            body,
        };
        let request = RuntimeBridge::load(
            async move { client.post_reply(&posted_under, &sent).await },
            move |board: &mut Self, result, cx| board.finish_reply(number, reply, result, cx),
            cx,
        );
        self.requests.send(number, request);
        Self::redraw_drawer(cx);
        true
    }

    fn finish_reply(
        &mut self,
        number: u64,
        reply: PostedReply,
        result: Result<Option<PostedComment>, Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        let PostedReply {
            comment_id,
            local_id,
            body,
        } = reply;
        match result {
            Ok(answer) => {
                if self.threads.reply_posted(&comment_id, &local_id, answer) {
                    self.read_replies(&comment_id, cx);
                }
            }
            Err(error) => {
                Self::take_in_failure(&error, cx);
                self.threads.reply_refused(&comment_id, &local_id);
                self.selection.uncount_reply(&comment_id);
                self.show_notice(Notice::ReplyNotPosted { error }, cx);
                cx.emit(ReplyNotPosted { comment_id, body });
            }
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::{BoardContent, NewestComments};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::{CommentAt, CommentsState, Notice, loaded_board};
    use crate::features::toasts::newest_notice;

    fn comment(id: &str, reply_count: u32) -> Comment {
        Comment {
            id: id.to_owned(),
            author: user("7", "Theo Martin"),
            date: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(60)),
            text: format!("Comment {id}"),
            images: Vec::new(),
            reply_count,
            mentions: Vec::new(),
            assignment: None,
        }
    }

    /// A board of one Task, `a`, selected, whose one Comment `c1` has one reply, `r1`, and the
    /// user replying in its thread, loaded.
    fn replying_in_thread_of_c1(cx: &mut TestAppContext) -> Entity<Board> {
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        let board = loaded_board(cx, content);
        board.update(cx, |board, cx| {
            board.select_task("a", cx);
            let newest = NewestComments {
                comments: vec![comment("c1", 1)],
                older: None,
            };
            board.finish_comments(Ok(newest), cx);
            board.reply_to("c1", cx);
            board.finish_replies("c1", Ok(vec![comment("r1", 0)]), cx);
        });
        board
    }

    #[test]
    fn a_task_opened_on_a_thread_shows_that_thread_unfolded() {
        let mut cx = TestAppContext::single();
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        let board = loaded_board(&mut cx, content);

        let reply = CommentAt {
            comment_id: "r1",
            thread_id: Some("c1"),
        };

        board.update(&mut cx, |board, cx| board.open_task("a", Some(reply), cx));

        board.read_with(&cx, |board, _| assert!(board.thread_is_unfolded("c1")));
    }

    fn reply_count_of_c1(board: &Entity<Board>, cx: &TestAppContext) -> Option<u32> {
        board.read_with(cx, |board, _| match board.comments() {
            CommentsState::Loaded(comments) => comments
                .iter()
                .find(|comment| comment.id == "c1")
                .map(|comment| comment.reply_count),
            CommentsState::Loading | CommentsState::Failed(_) => None,
        })
    }

    fn replies_of_c1(board: &Entity<Board>, cx: &TestAppContext) -> Vec<(String, String)> {
        board.read_with(cx, |board, _| match board.thread("c1") {
            Some(ThreadState::Loaded(replies)) => replies
                .iter()
                .map(|reply| (reply.id.clone(), reply.text.clone()))
                .collect(),
            _ => Vec::new(),
        })
    }

    #[test]
    fn replying_opens_the_composer_of_the_thread() {
        let mut cx = TestAppContext::single();

        let board = replying_in_thread_of_c1(&mut cx);

        board.read_with(&cx, |board, _| {
            assert_eq!(board.replying_to(), Some("c1"));
            assert!(board.thread_is_unfolded("c1"));
        });
    }

    #[test]
    fn a_posted_reply_shows_at_once_sending_by_the_authorized_user() {
        let mut cx = TestAppContext::single();
        let board = replying_in_thread_of_c1(&mut cx);

        let posted = board.update(&mut cx, |board, cx| {
            board.post_reply(&CommentBody::plain("  On it.  "), cx)
        });

        assert!(posted);
        let replies = replies_of_c1(&board, &cx);
        let (local_id, text) = replies.last().expect("the reply shows");
        assert_eq!(text, "On it.");
        board.read_with(&cx, |board, _| {
            assert!(board.reply_is_sending(local_id));
        });
    }

    #[test]
    fn a_posted_reply_counts_on_its_comment() {
        let mut cx = TestAppContext::single();
        let board = replying_in_thread_of_c1(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.post_reply(&CommentBody::plain("On it."), cx)
        });

        assert_eq!(reply_count_of_c1(&board, &cx), Some(2));
    }

    #[test]
    fn a_blank_reply_is_not_posted() {
        let mut cx = TestAppContext::single();
        let board = replying_in_thread_of_c1(&mut cx);

        let posted = board.update(&mut cx, |board, cx| {
            board.post_reply(&CommentBody::plain(" \n "), cx)
        });

        assert!(!posted);
        assert_eq!(replies_of_c1(&board, &cx).len(), 1);
    }

    #[test]
    fn a_refused_reply_is_taken_away_uncounted_and_told_by_the_notice() {
        let mut cx = TestAppContext::single();
        let board = replying_in_thread_of_c1(&mut cx);
        board.update(&mut cx, |board, cx| {
            board.post_reply(&CommentBody::plain("On it."), cx)
        });
        let (local_id, _) = replies_of_c1(&board, &cx).pop().expect("the reply shows");

        board.update(&mut cx, |board, cx| {
            let refusal = Error::Api {
                status: 404,
                message: Some("Comment not found".to_owned()),
                code: None,
            };
            let reply = PostedReply {
                comment_id: "c1".to_owned(),
                local_id,
                body: CommentBody::plain("On it."),
            };
            board.finish_reply(0, reply, Err(refusal), cx);
        });

        assert_eq!(
            replies_of_c1(&board, &cx),
            [("r1".into(), "Comment r1".into())]
        );
        assert_eq!(reply_count_of_c1(&board, &cx), Some(1));
        let told = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(notice, Some(Notice::ReplyNotPosted { .. }))
            })
        });
        assert!(told, "the notice tells the reply was not posted");
    }
}
