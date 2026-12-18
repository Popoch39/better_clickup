//! The Comment of a Task asked for from outside the Board view, such as from a Notification, that
//! the drawer or the sheet brings into view once the Task shows it.

use super::task_selection::CommentsState;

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
    request: u64,
}

/// The Comment to bring into view, with the number of the request, so that a view brings it
/// into view once per request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShownComment<'a> {
    pub request: u64,
    pub comment_id: &'a str,
}

impl CommentToShow {
    /// Asks for the Comment `comment_id` of the Task `task_id`, in place of the one asked for
    /// before; none drops it.
    pub(super) fn ask(&mut self, task_id: &str, comment_id: Option<&str>) {
        self.asked = comment_id.map(|comment_id| {
            self.requests += 1;
            Asked {
                task_id: task_id.to_owned(),
                comment_id: comment_id.to_owned(),
                request: self.requests,
            }
        });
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

    /// The Comment asked for, once the Task `selected` is the one asked for and `comments`,
    /// its Comments as far as they are loaded, hold it.
    pub(super) fn shown(
        &self,
        selected: Option<&str>,
        comments: &CommentsState,
    ) -> Option<ShownComment<'_>> {
        let asked = self.asked.as_ref()?;
        if selected != Some(asked.task_id.as_str()) {
            return None;
        }
        let CommentsState::Loaded(comments) = comments else {
            return None;
        };
        comments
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

    use super::{CommentToShow, ShownComment};
    use crate::features::board::fixtures::user;
    use crate::features::board::state::CommentsState;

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

    fn asked_for_c2_of_a() -> CommentToShow {
        let mut to_show = CommentToShow::default();
        to_show.ask("a", Some("c2"));
        to_show
    }

    #[test]
    fn the_comment_shows_once_the_task_shows_it_among_its_comments() {
        let to_show = asked_for_c2_of_a();

        let shown = to_show.shown(Some("a"), &loaded(&["c1", "c2", "c3"]));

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

        assert_eq!(to_show.shown(Some("a"), &CommentsState::Loading), None);
        let failed = CommentsState::Failed(Error::Unauthorized);
        assert_eq!(to_show.shown(Some("a"), &failed), None);
    }

    #[test]
    fn nothing_shows_while_another_task_is_selected() {
        let to_show = asked_for_c2_of_a();

        assert_eq!(to_show.shown(Some("b"), &loaded(&["c2"])), None);
    }

    #[test]
    fn a_comment_the_task_no_longer_has_does_not_show() {
        let to_show = asked_for_c2_of_a();

        assert_eq!(to_show.shown(Some("a"), &loaded(&["c1"])), None);
    }

    #[test]
    fn asking_again_for_the_same_comment_is_a_new_request() {
        let mut to_show = asked_for_c2_of_a();
        to_show.ask("a", Some("c2"));

        let shown = to_show.shown(Some("a"), &loaded(&["c2"]));

        assert_eq!(shown.map(|shown| shown.request), Some(2));
    }

    #[test]
    fn opening_the_task_without_a_comment_drops_the_one_asked_for() {
        let mut to_show = asked_for_c2_of_a();
        to_show.ask("a", None);

        assert_eq!(to_show.shown(Some("a"), &loaded(&["c2"])), None);
    }

    #[test]
    fn selecting_another_task_drops_the_comment_asked_for() {
        let mut to_show = asked_for_c2_of_a();
        to_show.follow_selection(Some("b"));
        to_show.follow_selection(Some("a"));

        assert_eq!(to_show.shown(Some("a"), &loaded(&["c2"])), None);
    }
}
