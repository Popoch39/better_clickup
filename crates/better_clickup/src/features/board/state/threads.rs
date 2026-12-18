//! The threads of the Comments of the selected Task: which are unfolded under their Comment,
//! and their replies, as far as they are loaded. A thread reads its replies each time it
//! unfolds; those loaded before show meanwhile.

use std::collections::{HashMap, HashSet};

use clickup::{Comment, Error};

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
}

impl Threads {
    pub(super) fn is_unfolded(&self, comment_id: &str) -> bool {
        self.unfolded.contains(comment_id)
    }

    /// The replies of the Comment `comment_id`, once its thread has unfolded.
    pub(super) fn replies(&self, comment_id: &str) -> Option<&ThreadState> {
        self.replies.get(comment_id)
    }

    /// Unfolds the thread of the Comment `comment_id`, or folds it away. Returns whether its
    /// replies are to be read: when it unfolds, unless they are being read already.
    pub(super) fn toggle(&mut self, comment_id: &str) -> bool {
        if self.unfolded.remove(comment_id) {
            return false;
        }
        self.unfolded.insert(comment_id.to_owned());
        self.start_read(comment_id)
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
            Ok(replies) => ThreadState::Loaded(replies),
            Err(error) => ThreadState::Failed(error),
        };
        self.replies.insert(comment_id.to_owned(), state);
    }

    /// Forgets every thread and the reads in flight, as another Task shows.
    pub(super) fn forget(&mut self) {
        self.unfolded.clear();
        self.replies.clear();
        self.reading.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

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
}
