//! The Comment of a Task asked for from outside the Board view, such as from a Notification, that
//! the drawer or the sheet brings into view once the Task shows it.

use super::task_selection::CommentsState;
use super::threads::ThreadState;

/// The Comment asked for, until another Task is selected.
#[derive(Default)]
pub(super) struct CommentToShow {
    asked: Option<Asked>,
    /// How many Comments were asked for, which tells a request from the one before.
    requests: u64,
}

struct Asked {
    task_id: String,
    comment_id: String,
    thread_id: Option<String>,
    request: u64,
}

/// A Comment of a Task to bring into view: a reply gives the Comment whose thread it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentAt<'a> {
    pub comment_id: &'a str,
    pub thread_id: Option<&'a str>,
}

/// The Comment to bring into view, with the number of the request, so that a view brings it
/// into view once per request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShownComment<'a> {
    pub request: u64,
    pub comment_id: &'a str,
}

impl CommentToShow {
    /// Asks for the Comment `comment` of the Task `task_id`, in place of the one asked for
    /// before; none drops it.
    pub(super) fn ask(&mut self, task_id: &str, comment: Option<CommentAt<'_>>) {
        self.asked = comment.map(|comment| {
            self.requests += 1;
            Asked {
                task_id: task_id.to_owned(),
                comment_id: comment.comment_id.to_owned(),
                thread_id: comment.thread_id.map(str::to_owned),
                request: self.requests,
            }
        });
    }

    /// The Comment whose thread holds the reply asked for, for a reply.
    pub(super) fn thread_id(&self) -> Option<&str> {
        self.asked.as_ref()?.thread_id.as_deref()
    }

    /// Drops the Comment asked for unless it is one of the Task `task_id`, which is selected,
    /// or of none when no Task is.
    pub(super) fn follow_selection(&mut self, task_id: Option<&str>) {
        if self
            .asked
            .as_ref()
            .is_some_and(|asked| Some(asked.task_id.as_str()) != task_id)
        {
            self.asked = None;
        }
    }

    /// The Comment asked for, once the Task `selected` is the one asked for and holds it: among
    /// `comments`, its Comments as far as they are loaded, or for a reply in `thread`, the
    /// replies of [`Self::thread_id`] as far as they are loaded.
    pub(super) fn shown(
        &self,
        selected: Option<&str>,
        comments: &CommentsState,
        thread: Option<&ThreadState>,
    ) -> Option<ShownComment<'_>> {
        let asked = self.asked.as_ref()?;
        if selected != Some(asked.task_id.as_str()) {
            return None;
        }
        let loaded = match (&asked.thread_id, comments, thread) {
            (None, CommentsState::Loaded(comments), _)
            | (Some(_), _, Some(ThreadState::Loaded(comments))) => comments,
            _ => return None,
        };
        loaded
            .iter()
            .any(|comment| comment.id == asked.comment_id)
            .then_some(ShownComment {
                request: asked.request,
                comment_id: &asked.comment_id,
            })
    }
}

#[cfg(test)]
mod tests {
    use clickup::{Comment, Error};

    use super::{CommentAt, CommentToShow, ShownComment};
    use crate::features::board::fixtures::user;
    use crate::features::board::state::{CommentsState, ThreadState};

    fn comment(id: &str) -> Comment {
        Comment {
            id: id.to_owned(),
            author: user("7", "Theo Martin"),
            date: None,
            text: format!("Comment {id}"),
            images: Vec::new(),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
        }
    }

    fn loaded(ids: &[&str]) -> CommentsState {
        CommentsState::Loaded(ids.iter().map(|id| comment(id)).collect())
    }

    fn at(comment_id: &str) -> CommentAt<'_> {
        CommentAt {
            comment_id,
            thread_id: None,
        }
    }

    fn asked_for_c2_of_a() -> CommentToShow {
        let mut to_show = CommentToShow::default();
        to_show.ask("a", Some(at("c2")));
        to_show
    }

    #[test]
    fn the_comment_shows_once_the_task_shows_it_among_its_comments() {
        let to_show = asked_for_c2_of_a();

        let shown = to_show.shown(Some("a"), &loaded(&["c1", "c2", "c3"]), None);

        assert_eq!(
            shown,
            Some(ShownComment {
                request: 1,
                comment_id: "c2"
            })
        );
    }

    #[test]
    fn nothing_shows_while_the_comments_load_or_failed_to() {
        let to_show = asked_for_c2_of_a();

        assert_eq!(
            to_show.shown(Some("a"), &CommentsState::Loading, None),
            None
        );
        let failed = CommentsState::Failed(Error::Unauthorized);
        assert_eq!(to_show.shown(Some("a"), &failed, None), None);
    }

    #[test]
    fn nothing_shows_while_another_task_is_selected() {
        let to_show = asked_for_c2_of_a();

        assert_eq!(to_show.shown(Some("b"), &loaded(&["c2"]), None), None);
    }

    #[test]
    fn a_comment_the_task_no_longer_has_does_not_show() {
        let to_show = asked_for_c2_of_a();

        assert_eq!(to_show.shown(Some("a"), &loaded(&["c1"]), None), None);
    }

    fn asked_for_reply_r2_of_c1() -> CommentToShow {
        let mut to_show = CommentToShow::default();
        to_show.ask(
            "a",
            Some(CommentAt {
                comment_id: "r2",
                thread_id: Some("c1"),
            }),
        );
        to_show
    }

    #[test]
    fn a_reply_shows_once_its_thread_shows_it() {
        let to_show = asked_for_reply_r2_of_c1();
        let thread = ThreadState::Loaded(vec![comment("r1"), comment("r2")]);

        let shown = to_show.shown(Some("a"), &loaded(&["c1"]), Some(&thread));

        assert_eq!(
            shown,
            Some(ShownComment {
                request: 1,
                comment_id: "r2"
            })
        );
    }

    #[test]
    fn a_reply_does_not_show_while_its_thread_loads() {
        let to_show = asked_for_reply_r2_of_c1();

        let shown = to_show.shown(Some("a"), &loaded(&["c1"]), Some(&ThreadState::Loading));

        assert_eq!(shown, None);
    }

    #[test]
    fn asking_again_for_the_same_comment_is_a_new_request() {
        let mut to_show = asked_for_c2_of_a();
        to_show.ask("a", Some(at("c2")));

        let shown = to_show.shown(Some("a"), &loaded(&["c2"]), None);

        assert_eq!(shown.map(|shown| shown.request), Some(2));
    }

    #[test]
    fn opening_the_task_without_a_comment_drops_the_one_asked_for() {
        let mut to_show = asked_for_c2_of_a();
        to_show.ask("a", None);

        assert_eq!(to_show.shown(Some("a"), &loaded(&["c2"]), None), None);
    }

    #[test]
    fn selecting_another_task_drops_the_comment_asked_for() {
        let mut to_show = asked_for_c2_of_a();
        to_show.follow_selection(Some("b"));
        to_show.follow_selection(Some("a"));

        assert_eq!(to_show.shown(Some("a"), &loaded(&["c2"]), None), None);
    }
}
