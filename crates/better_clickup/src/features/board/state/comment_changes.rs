//! The Comments the user posts on the selected Task, edits or deletes, shown before ClickUp
//! answers: a posted Comment shows at once, sending, an edit shows at once, and a deleted one
//! folds away.

use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use clickup::{Comment, CommentBody, PostedComment, User};

use crate::features::board::remote_change::apply_newest_comments;

/// What tells a Comment posted here from those ClickUp numbered, until ClickUp answers.
const LOCAL_ID_PREFIX: &str = "local-";

#[derive(Default)]
pub(super) struct CommentChanges {
    /// The local ids of the Comments posted and not answered yet.
    sending: HashSet<String>,
    /// The ids of the Comments being deleted, which fold away while ClickUp is asked.
    deleting: HashSet<String>,
    /// The ids of the Comments deleted, which a read of the Comments asked before may still list.
    deleted: HashSet<String>,
    /// The Comments whose edit ClickUp is saving, by their id.
    saving: HashMap<String, SavingEdit>,
    /// Numbers the local ids.
    count: u64,
}

/// An edit of a Comment ClickUp has not answered yet: the text it had, given back if ClickUp
/// refuses, and the text it shows meanwhile, which a Refresh does not undo.
struct SavingEdit {
    before: String,
    after: String,
}

impl CommentChanges {
    pub(super) fn is_sending(&self, comment_id: &str) -> bool {
        self.sending.contains(comment_id)
    }

    pub(super) fn is_deleting(&self, comment_id: &str) -> bool {
        self.deleting.contains(comment_id)
    }

    pub(super) fn is_saving(&self, comment_id: &str) -> bool {
        self.saving.contains_key(comment_id)
    }

    /// Whether `me`, the Authorized User, may edit `comment` here: one they wrote, that an edit
    /// keeps whole, and that is neither sending, being deleted nor being saved.
    pub(super) fn can_edit(&self, comment: &Comment, me: &User) -> bool {
        comment.author.id == me.id
            && comment.edits_without_loss()
            && !self.is_sending(&comment.id)
            && !self.is_deleting(&comment.id)
            && !self.is_saving(&comment.id)
    }

    /// Shows `text` as the text of the Comment `comment_id` of `comments` at once, while ClickUp
    /// saves it, and returns the Comment as it was, which the edit sends. None when `me` may not
    /// edit it (see [`Self::can_edit`]), it is not there, or `text` changes nothing.
    pub(super) fn start_edit(
        &mut self,
        comments: &mut [Comment],
        me: &User,
        comment_id: &str,
        text: &str,
    ) -> Option<Comment> {
        let comment = comments
            .iter_mut()
            .find(|comment| comment.id == comment_id)?;
        if !self.can_edit(comment, me) || comment.text == text {
            return None;
        }
        let before = comment.clone();
        comment.text = text.to_owned();
        self.saving.insert(
            comment_id.to_owned(),
            SavingEdit {
                before: before.text.clone(),
                after: text.to_owned(),
            },
        );
        Some(before)
    }

    /// Takes in ClickUp's answer to the edit of `comment_id`: the edit stays once `saved`, and
    /// the Comment gets its old text back when ClickUp refused it.
    pub(super) fn finish_edit(&mut self, comments: &mut [Comment], comment_id: &str, saved: bool) {
        let Some(edit) = self.saving.remove(comment_id) else {
            return;
        };
        if saved {
            return;
        }
        if let Some(comment) = comments.iter_mut().find(|comment| comment.id == comment_id) {
            comment.text = edit.before;
        }
    }

    /// Shows again the edits being saved over `comments`, which a read asked before them may
    /// list with their old text.
    fn keep_saving_edits(&self, comments: &mut [Comment]) {
        for comment in comments {
            if let Some(edit) = self.saving.get(&comment.id) {
                comment.text.clone_from(&edit.after);
            }
        }
    }

    /// Adds `body`, with its Mentions, written by `author` at `now`, after `comments`, as
    /// sending, and returns its local id.
    pub(super) fn post(
        &mut self,
        comments: &mut Vec<Comment>,
        author: &User,
        body: &CommentBody,
        now: SystemTime,
    ) -> String {
        self.count += 1;
        let local_id = format!("{LOCAL_ID_PREFIX}{}", self.count);
        comments.push(Comment {
            id: local_id.clone(),
            author: author.clone(),
            date: Some(now),
            text: body.text.clone(),
            reply_count: 0,
            mentions: body.mentions.clone(),
            assignment: None,
            images: Vec::new(),
        });
        self.sending.insert(local_id.clone());
        local_id
    }

    /// Takes in ClickUp's answer to the Comment posted as `local_id`: it takes the id and date
    /// ClickUp gave it, or leaves `comments` when ClickUp refused it (`None`). A Comment a
    /// Refresh brought in meanwhile stands for it.
    pub(super) fn posted(
        &mut self,
        comments: &mut Vec<Comment>,
        local_id: &str,
        answer: Option<PostedComment>,
    ) {
        self.sending.remove(local_id);
        let Some(at) = comments.iter().position(|comment| comment.id == local_id) else {
            return;
        };
        match answer {
            Some(posted) if !comments.iter().any(|comment| comment.id == posted.id) => {
                let comment = &mut comments[at];
                comment.id = posted.id;
                comment.date = posted.date.or(comment.date);
            }
            _ => {
                comments.remove(at);
            }
        }
    }

    /// Notes that ClickUp took the Comment posted as `local_id` without telling its id: it is
    /// no longer sending, and stays as it is.
    pub(super) fn settle(&mut self, local_id: &str) {
        self.sending.remove(local_id);
    }

    /// Starts deleting the Comment `comment_id` of `comments`, which folds away meanwhile.
    /// Returns whether it started: not for a Comment sending, being deleted or not there.
    pub(super) fn start_delete(&mut self, comments: &[Comment], comment_id: &str) -> bool {
        let deletable =
            comments.iter().any(|comment| comment.id == comment_id) && !self.is_sending(comment_id);
        deletable && self.deleting.insert(comment_id.to_owned())
    }

    /// Ends the deletion of `comment`: gone from `comments` once deleted, else back in its
    /// place, by date, even when a read of the Comments left it out meanwhile.
    pub(super) fn finish_delete(
        &mut self,
        comments: &mut Vec<Comment>,
        comment: &Comment,
        deleted: bool,
    ) {
        self.deleting.remove(&comment.id);
        if deleted {
            comments.retain(|shown| shown.id != comment.id);
            self.deleted.insert(comment.id.clone());
        } else if !comments.iter().any(|shown| shown.id == comment.id) {
            let place = comments
                .iter()
                .position(|shown| shown.date > comment.date)
                .unwrap_or(comments.len());
            comments.insert(place, comment.clone());
        }
    }

    /// Leaves out of `comments`, as ClickUp listed them, those deleted here.
    pub(super) fn without_deleted(&self, comments: &mut Vec<Comment>) {
        comments.retain(|comment| !self.deleted.contains(&comment.id));
    }

    /// Puts `newest`, the newest Comments ClickUp lists, among `comments`, keeping those still
    /// sending, and returns whether that changed them.
    pub(super) fn merge_newest(
        &self,
        comments: &mut Vec<Comment>,
        mut newest: Vec<Comment>,
    ) -> bool {
        let sending: Vec<Comment> = comments
            .iter()
            .filter(|comment| self.is_sending(&comment.id))
            .cloned()
            .collect();
        self.without_deleted(&mut newest);
        self.keep_saving_edits(&mut newest);
        let mut changed = apply_newest_comments(comments, newest);
        for comment in sending {
            if !comments.iter().any(|kept| kept.id == comment.id) {
                comments.push(comment);
                changed = true;
            }
        }
        changed
    }

    /// Puts `older`, Comments ClickUp lists as older than `comments`, before them, but for
    /// those shown already or deleted here, and returns whether that changed them.
    pub(super) fn merge_older(&self, comments: &mut Vec<Comment>, mut older: Vec<Comment>) -> bool {
        self.without_deleted(&mut older);
        older.retain(|comment| !comments.iter().any(|shown| shown.id == comment.id));
        if older.is_empty() {
            return false;
        }
        comments.splice(0..0, older);
        true
    }

    /// Forgets the Comments sending, being deleted or being saved, as the Comments shown load
    /// again: their answers no longer have them to settle.
    pub(super) fn forget_pending(&mut self) {
        self.sending.clear();
        self.deleting.clear();
        self.saving.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::features::board::fixtures::user;

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn comment(id: &str, seconds: u64) -> Comment {
        Comment {
            id: id.to_owned(),
            author: user("1", "Ada"),
            date: Some(at(seconds)),
            text: format!("Comment {id}"),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
            images: Vec::new(),
        }
    }

    fn ids(comments: &[Comment]) -> Vec<&str> {
        comments.iter().map(|comment| comment.id.as_str()).collect()
    }

    fn with_mention(mut comment: Comment) -> Comment {
        comment.text = "@Bo can you check?".to_owned();
        comment.mentions = vec![clickup::Mention {
            mentioned: clickup::Mentioned::User("2".to_owned()),
            name: "Bo".to_owned(),
            range: 0..3,
        }];
        comment
    }

    #[test]
    fn shows_an_edit_of_my_comment_at_once_while_clickup_saves_it() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];

        let before = changes.start_edit(&mut comments, &user("1", "Ada"), "c1", "Edited.");

        assert_eq!(
            before.map(|before| before.text),
            Some("Comment c1".to_owned())
        );
        assert_eq!(comments[0].text, "Edited.");
        assert!(changes.is_saving("c1"));
    }

    #[test]
    fn keeps_an_edit_clickup_saved() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];
        changes.start_edit(&mut comments, &user("1", "Ada"), "c1", "Edited.");

        changes.finish_edit(&mut comments, "c1", true);

        assert_eq!(comments[0].text, "Edited.");
        assert!(!changes.is_saving("c1"));
    }

    #[test]
    fn gives_the_old_text_back_when_clickup_refuses_the_edit() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];
        changes.start_edit(&mut comments, &user("1", "Ada"), "c1", "Edited.");

        changes.finish_edit(&mut comments, "c1", false);

        assert_eq!(comments[0].text, "Comment c1");
    }

    #[test]
    fn keeps_an_edit_being_saved_through_a_refresh() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];
        changes.start_edit(&mut comments, &user("1", "Ada"), "c1", "Edited.");

        changes.merge_newest(&mut comments, vec![comment("c1", 10)]);

        assert_eq!(comments[0].text, "Edited.");
    }

    #[test]
    fn does_not_edit_a_comment_of_someone_else() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];

        let before = changes.start_edit(&mut comments, &user("2", "Bo"), "c1", "Edited.");

        assert!(before.is_none());
        assert_eq!(comments[0].text, "Comment c1");
    }

    #[test]
    fn does_not_offer_to_edit_a_comment_an_edit_would_lose_a_mention_of() {
        let changes = CommentChanges::default();

        assert!(!changes.can_edit(&with_mention(comment("c1", 10)), &user("1", "Ada")));
    }

    #[test]
    fn offers_to_edit_a_plain_comment_of_mine() {
        let changes = CommentChanges::default();

        assert!(changes.can_edit(&comment("c1", 10), &user("1", "Ada")));
    }

    #[test]
    fn does_not_send_an_edit_that_changes_nothing() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];

        let before = changes.start_edit(&mut comments, &user("1", "Ada"), "c1", "Comment c1");

        assert!(before.is_none());
        assert!(!changes.is_saving("c1"));
    }

    #[test]
    fn does_not_edit_a_comment_still_sending() {
        let mut changes = CommentChanges::default();
        let mut comments = Vec::new();
        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );

        let before = changes.start_edit(&mut comments, &user("1", "Ada"), &local_id, "Edited.");

        assert!(before.is_none());
    }

    #[test]
    fn shows_a_posted_comment_at_once_as_sending() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];

        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );

        assert_eq!(ids(&comments), ["c1", local_id.as_str()]);
        assert!(changes.is_sending(&local_id));
    }

    #[test]
    fn takes_the_id_and_date_clickup_gave_the_posted_comment() {
        let mut changes = CommentChanges::default();
        let mut comments = Vec::new();
        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );

        let posted = PostedComment {
            id: "c9".to_owned(),
            date: Some(at(21)),
        };
        changes.posted(&mut comments, &local_id, Some(posted));

        assert_eq!(ids(&comments), ["c9"]);
        assert_eq!(comments[0].date, Some(at(21)));
        assert!(!changes.is_sending(&local_id));
    }

    #[test]
    fn takes_back_a_comment_clickup_refused() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];
        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );

        changes.posted(&mut comments, &local_id, None);

        assert_eq!(ids(&comments), ["c1"]);
    }

    #[test]
    fn keeps_a_sending_comment_through_a_refresh() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];
        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );

        changes.merge_newest(&mut comments, vec![comment("c1", 10), comment("c2", 15)]);

        assert_eq!(ids(&comments), ["c1", "c2", local_id.as_str()]);
    }

    #[test]
    fn does_not_show_twice_a_posted_comment_a_refresh_brought_first() {
        let mut changes = CommentChanges::default();
        let mut comments = Vec::new();
        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );
        changes.merge_newest(&mut comments, vec![comment("c9", 21)]);

        let posted = PostedComment {
            id: "c9".to_owned(),
            date: Some(at(21)),
        };
        changes.posted(&mut comments, &local_id, Some(posted));

        assert_eq!(ids(&comments), ["c9"]);
    }

    #[test]
    fn keeps_a_comment_being_deleted_until_clickup_deletes_it() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10), comment("c2", 15)];

        assert!(changes.start_delete(&comments, "c1"));
        assert!(changes.is_deleting("c1"));
        assert_eq!(ids(&comments), ["c1", "c2"]);

        changes.finish_delete(&mut comments, &comment("c1", 10), true);

        assert_eq!(ids(&comments), ["c2"]);
        assert!(!changes.is_deleting("c1"));
    }

    #[test]
    fn keeps_a_comment_clickup_refused_to_delete() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10)];
        changes.start_delete(&comments, "c1");

        changes.finish_delete(&mut comments, &comment("c1", 10), false);

        assert_eq!(ids(&comments), ["c1"]);
        assert!(!changes.is_deleting("c1"));
    }

    #[test]
    fn does_not_delete_a_comment_still_sending() {
        let mut changes = CommentChanges::default();
        let mut comments = Vec::new();
        let local_id = changes.post(
            &mut comments,
            &user("1", "Ada"),
            &CommentBody::plain("On it."),
            at(20),
        );

        assert!(!changes.start_delete(&comments, &local_id));
    }

    #[test]
    fn puts_the_older_comments_before_those_shown() {
        let changes = CommentChanges::default();
        let mut comments = vec![comment("c3", 30), comment("c4", 40)];

        let changed =
            changes.merge_older(&mut comments, vec![comment("c1", 10), comment("c2", 20)]);

        assert!(changed);
        assert_eq!(ids(&comments), ["c1", "c2", "c3", "c4"]);
    }

    #[test]
    fn does_not_show_twice_an_older_comment_shown_already() {
        let changes = CommentChanges::default();
        let mut comments = vec![comment("c2", 20), comment("c3", 30)];

        changes.merge_older(&mut comments, vec![comment("c1", 10), comment("c2", 20)]);

        assert_eq!(ids(&comments), ["c1", "c2", "c3"]);
    }

    #[test]
    fn leaves_out_an_older_comment_deleted_here() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10), comment("c3", 30)];
        changes.start_delete(&comments, "c1");
        changes.finish_delete(&mut comments, &comment("c1", 10), true);

        let changed = changes.merge_older(&mut comments, vec![comment("c1", 10)]);

        assert!(!changed);
        assert_eq!(ids(&comments), ["c3"]);
    }

    #[test]
    fn leaves_out_a_deleted_comment_a_late_refresh_still_lists() {
        let mut changes = CommentChanges::default();
        let mut comments = vec![comment("c1", 10), comment("c2", 15)];
        changes.start_delete(&comments, "c2");
        changes.finish_delete(&mut comments, &comment("c2", 15), true);

        changes.merge_newest(&mut comments, vec![comment("c1", 10), comment("c2", 15)]);

        assert_eq!(ids(&comments), ["c1"]);
    }
}
