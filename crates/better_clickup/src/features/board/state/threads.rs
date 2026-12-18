//! The threads of the Comments of the selected Task: which are unfolded under their Comment,
//! and their replies, as far as they are loaded, with those the user posts. A thread reads its
//! replies each time it unfolds; those loaded before show meanwhile. A posted reply shows at once
//! at the end of its thread, sending, until ClickUp answers.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use clickup::{Comment, CommentBody, Error, PostedComment, User};

use super::comment_changes::CommentChanges;

/// The replies of a Comment, as far as they are loaded.
pub enum ThreadState {
    Loading,
    Loaded(Vec<Comment>),
    Failed(Error),
}

#[derive(Default)]
pub(super) struct Threads {
    /// The ids of the Comments whose thread is unfolded.
    unfolded: HashSet<String>,
    /// The replies of each Comment whose thread unfolded, by the id of the Comment.
    replies: HashMap<String, ThreadState>,
    /// The ids of the Comments whose replies are being read.
    reading: HashSet<String>,
    /// The id of the Comment whose thread the user is replying in, its composer open.
    replying: Option<String>,
    /// The replies posted and not answered yet.
    posted: CommentChanges,
}

impl Threads {
    pub(super) fn is_unfolded(&self, comment_id: &str) -> bool {
        self.unfolded.contains(comment_id)
    }

    /// The ids of the Comments whose thread is unfolded.
    pub(super) fn unfolded(&self) -> impl Iterator<Item = &str> {
        self.unfolded.iter().map(String::as_str)
    }

    /// The replies of the Comment `comment_id`, once its thread has unfolded.
    pub(super) fn replies(&self, comment_id: &str) -> Option<&ThreadState> {
        self.replies.get(comment_id)
    }

    /// Unfolds the thread of the Comment `comment_id`, or folds it away. Returns whether its
    /// replies are to be read: when it unfolds, unless they are being read already.
    pub(super) fn toggle(&mut self, comment_id: &str) -> bool {
        if self.unfolded.remove(comment_id) {
            if self.replying.as_deref() == Some(comment_id) {
                self.replying = None;
            }
            return false;
        }
        self.unfolded.insert(comment_id.to_owned());
        self.start_read(comment_id)
    }

    /// The id of the Comment whose thread the user is replying in.
    pub(super) fn replying_to(&self) -> Option<&str> {
        self.replying.as_deref()
    }

    /// Opens the composer at the end of the thread of the Comment `comment_id`, unfolding it.
    /// Returns whether its replies are to be read: when it unfolds.
    pub(super) fn reply_to(&mut self, comment_id: &str) -> bool {
        self.replying = Some(comment_id.to_owned());
        if self.unfolded.contains(comment_id) {
            return false;
        }
        self.toggle(comment_id)
    }

    /// Closes the composer of the thread replied in, and returns whether one was open.
    pub(super) fn stop_replying(&mut self) -> bool {
        self.replying.take().is_some()
    }

    /// Whether the reply `reply_id` was posted here and ClickUp has not answered yet.
    pub(super) fn reply_is_sending(&self, reply_id: &str) -> bool {
        self.posted.is_sending(reply_id)
    }

    /// Shows `body`, by `author` at `now`, at the end of the thread of the Comment
    /// `comment_id`, as sending, and returns its local id. None while the replies are not
    /// loaded.
    pub(super) fn post_reply(
        &mut self,
        comment_id: &str,
        author: &User,
        body: &CommentBody,
        now: SystemTime,
    ) -> Option<String> {
        let Some(ThreadState::Loaded(replies)) = self.replies.get_mut(comment_id) else {
            return None;
        };
        Some(self.posted.post(replies, author, body, now))
    }

    /// Takes in that ClickUp took the reply posted as `local_id` under `comment_id`: it takes
    /// the id and the date ClickUp gave it. Without them, it stays as it is and the thread is to
    /// be read again for them: returns whether that read is to start.
    pub(super) fn reply_posted(
        &mut self,
        comment_id: &str,
        local_id: &str,
        answer: Option<PostedComment>,
    ) -> bool {
        let Some(posted) = answer else {
            self.posted.settle(local_id);
            return self.replies.contains_key(comment_id) && self.start_read(comment_id);
        };
        match self.replies.get_mut(comment_id) {
            Some(ThreadState::Loaded(replies)) => {
                self.posted.posted(replies, local_id, Some(posted));
            }
            _ => self.posted.settle(local_id),
        }
        false
    }

    /// Takes away the reply posted as `local_id` under `comment_id`, which ClickUp refused.
    pub(super) fn reply_refused(&mut self, comment_id: &str, local_id: &str) {
        match self.replies.get_mut(comment_id) {
            Some(ThreadState::Loaded(replies)) => self.posted.posted(replies, local_id, None),
            _ => self.posted.settle(local_id),
        }
    }

    /// Reads again the replies of the Comment `comment_id`, after they failed to load. Returns
    /// whether they are to be read: unless they are being read already.
    pub(super) fn retry(&mut self, comment_id: &str) -> bool {
        self.start_read(comment_id)
    }

    /// Notes that the replies of `comment_id` are being read, loading unless some are shown,
    /// and returns whether that read is to start.
    fn start_read(&mut self, comment_id: &str) -> bool {
        if !self.reading.insert(comment_id.to_owned()) {
            return false;
        }
        let shown = matches!(self.replies.get(comment_id), Some(ThreadState::Loaded(_)));
        if !shown {
            self.replies
                .insert(comment_id.to_owned(), ThreadState::Loading);
        }
        true
    }

    /// Takes in `result`, the replies read of the Comment `comment_id`. Those of a read
    /// forgotten meanwhile are left out.
    pub(super) fn finish(&mut self, comment_id: &str, result: Result<Vec<Comment>, Error>) {
        if !self.reading.remove(comment_id) {
            return;
        }
        let state = match result {
            Ok(mut replies) => {
                self.keep_sending(comment_id, &mut replies);
                ThreadState::Loaded(replies)
            }
            Err(error) => ThreadState::Failed(error),
        };
        self.replies.insert(comment_id.to_owned(), state);
    }

    /// Puts the replies still sending under `comment_id` at the end of `replies`, as read.
    fn keep_sending(&self, comment_id: &str, replies: &mut Vec<Comment>) {
        let Some(ThreadState::Loaded(shown)) = self.replies.get(comment_id) else {
            return;
        };
        let sending = shown
            .iter()
            .filter(|reply| self.posted.is_sending(&reply.id))
            .cloned();
        replies.extend(sending);
    }

    /// Forgets every thread and the reads in flight, as another Task shows.
    pub(super) fn forget(&mut self) {
        self.unfolded.clear();
        self.replies.clear();
        self.reading.clear();
        self.replying = None;
        self.posted.forget_pending();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::PostedComment;

    use super::*;
    use crate::features::board::fixtures::user;

    fn reply(id: &str) -> Comment {
        Comment {
            id: id.to_owned(),
            author: user("7", "Theo Martin"),
            date: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(60)),
            text: format!("Reply {id}"),
            images: Vec::new(),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
        }
    }

    fn refusal() -> Error {
        Error::Api {
            status: 500,
            message: None,
            code: None,
        }
    }

    fn shown_ids(threads: &Threads, comment_id: &str) -> Option<Vec<String>> {
        match threads.replies(comment_id)? {
            ThreadState::Loaded(replies) => {
                Some(replies.iter().map(|reply| reply.id.clone()).collect())
            }
            ThreadState::Loading | ThreadState::Failed(_) => None,
        }
    }

    #[test]
    fn a_thread_is_folded_until_it_unfolds() {
        let threads = Threads::default();

        assert!(!threads.is_unfolded("c1"));
        assert!(threads.replies("c1").is_none());
    }

    #[test]
    fn unfolding_a_thread_shows_its_replies_loading_and_asks_for_them() {
        let mut threads = Threads::default();

        let read = threads.toggle("c1");

        assert!(read);
        assert!(threads.is_unfolded("c1"));
        assert!(matches!(threads.replies("c1"), Some(ThreadState::Loading)));
    }

    #[test]
    fn the_replies_show_once_loaded() {
        let mut threads = Threads::default();
        threads.toggle("c1");

        threads.finish("c1", Ok(vec![reply("r1"), reply("r2")]));

        assert_eq!(
            shown_ids(&threads, "c1"),
            Some(vec!["r1".into(), "r2".into()])
        );
    }

    #[test]
    fn replies_that_fail_to_load_show_why() {
        let mut threads = Threads::default();
        threads.toggle("c1");

        threads.finish("c1", Err(refusal()));

        assert!(matches!(
            threads.replies("c1"),
            Some(ThreadState::Failed(_))
        ));
    }

    #[test]
    fn folding_a_thread_asks_for_nothing() {
        let mut threads = Threads::default();
        threads.toggle("c1");

        let read = threads.toggle("c1");

        assert!(!read);
        assert!(!threads.is_unfolded("c1"));
    }

    #[test]
    fn a_thread_unfolded_again_shows_its_replies_at_once_while_they_are_read_again() {
        let mut threads = Threads::default();
        threads.toggle("c1");
        threads.finish("c1", Ok(vec![reply("r1")]));
        threads.toggle("c1");

        let read = threads.toggle("c1");

        assert!(read);
        assert_eq!(shown_ids(&threads, "c1"), Some(vec!["r1".into()]));
    }

    #[test]
    fn a_thread_still_loading_is_not_asked_for_twice() {
        let mut threads = Threads::default();
        threads.toggle("c1");
        threads.toggle("c1");

        let read = threads.toggle("c1");

        assert!(!read);
    }

    #[test]
    fn a_failed_thread_loads_again_when_asked() {
        let mut threads = Threads::default();
        threads.toggle("c1");
        threads.finish("c1", Err(refusal()));

        let read = threads.retry("c1");

        assert!(read);
        assert!(matches!(threads.replies("c1"), Some(ThreadState::Loading)));
    }

    #[test]
    fn the_replies_of_a_thread_forgotten_meanwhile_are_left_out() {
        let mut threads = Threads::default();
        threads.toggle("c1");
        threads.forget();

        threads.finish("c1", Ok(vec![reply("r1")]));

        assert!(threads.replies("c1").is_none());
        assert!(!threads.is_unfolded("c1"));
    }

    fn me() -> clickup::User {
        user("183", "Maya Chen")
    }

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// Threads with the one of `c1` unfolded and loaded with `r1`.
    fn loaded_thread() -> Threads {
        let mut threads = Threads::default();
        threads.toggle("c1");
        threads.finish("c1", Ok(vec![reply("r1")]));
        threads
    }

    #[test]
    fn replying_to_a_folded_thread_unfolds_it_and_asks_for_its_replies() {
        let mut threads = Threads::default();

        let read = threads.reply_to("c1");

        assert!(read);
        assert!(threads.is_unfolded("c1"));
        assert_eq!(threads.replying_to(), Some("c1"));
    }

    #[test]
    fn replying_to_an_unfolded_thread_leaves_it_unfolded() {
        let mut threads = loaded_thread();

        let read = threads.reply_to("c1");

        assert!(!read);
        assert!(threads.is_unfolded("c1"));
    }

    #[test]
    fn folding_the_thread_replied_to_stops_replying() {
        let mut threads = loaded_thread();
        threads.reply_to("c1");

        threads.toggle("c1");

        assert_eq!(threads.replying_to(), None);
    }

    #[test]
    fn a_posted_reply_shows_at_once_at_the_end_of_its_thread_as_sending() {
        let mut threads = loaded_thread();

        let local_id = threads
            .post_reply("c1", &me(), &CommentBody::plain("On it."), at(120))
            .expect("the reply is posted");

        assert_eq!(
            shown_ids(&threads, "c1"),
            Some(vec!["r1".into(), local_id.clone()])
        );
        assert!(threads.reply_is_sending(&local_id));
    }

    #[test]
    fn no_reply_is_posted_while_the_thread_loads() {
        let mut threads = Threads::default();
        threads.toggle("c1");

        let posted = threads.post_reply("c1", &me(), &CommentBody::plain("On it."), at(120));

        assert!(posted.is_none());
    }

    #[test]
    fn a_reply_takes_the_id_and_date_clickup_gave_it() {
        let mut threads = loaded_thread();
        let local_id = threads
            .post_reply("c1", &me(), &CommentBody::plain("On it."), at(120))
            .expect("the reply is posted");

        let posted = PostedComment {
            id: "r2".to_owned(),
            date: Some(at(121)),
        };
        let read = threads.reply_posted("c1", &local_id, Some(posted));

        assert!(!read);
        assert_eq!(
            shown_ids(&threads, "c1"),
            Some(vec!["r1".into(), "r2".into()])
        );
        assert!(!threads.reply_is_sending("r2"));
    }

    #[test]
    fn a_reply_clickup_took_without_its_id_stays_while_the_thread_is_read_again() {
        let mut threads = loaded_thread();
        let local_id = threads
            .post_reply("c1", &me(), &CommentBody::plain("On it."), at(120))
            .expect("the reply is posted");

        let read = threads.reply_posted("c1", &local_id, None);

        assert!(read);
        assert!(!threads.reply_is_sending(&local_id));
        assert_eq!(shown_ids(&threads, "c1"), Some(vec!["r1".into(), local_id]));
    }

    #[test]
    fn a_reply_clickup_refused_is_taken_away() {
        let mut threads = loaded_thread();
        let local_id = threads
            .post_reply("c1", &me(), &CommentBody::plain("On it."), at(120))
            .expect("the reply is posted");

        threads.reply_refused("c1", &local_id);

        assert_eq!(shown_ids(&threads, "c1"), Some(vec!["r1".into()]));
        assert!(!threads.reply_is_sending(&local_id));
    }

    #[test]
    fn a_sending_reply_stays_through_a_read_of_its_thread() {
        let mut threads = loaded_thread();
        let local_id = threads
            .post_reply("c1", &me(), &CommentBody::plain("On it."), at(120))
            .expect("the reply is posted");
        threads.retry("c1");

        threads.finish("c1", Ok(vec![reply("r1"), reply("r0")]));

        assert_eq!(
            shown_ids(&threads, "c1"),
            Some(vec!["r1".into(), "r0".into(), local_id])
        );
    }
}
