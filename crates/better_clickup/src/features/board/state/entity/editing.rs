//! What the user changes from the drawer or the sheet of a Task: its name, description, Status,
//! priority, dates, assignees, time estimate, Sprint points, tags, Custom Fields and Checklist
//! items, and the
//! Comments they post, edit or delete. Each change shows at once, is sent to ClickUp, and rolls back
//! with a notice when ClickUp refuses it.

use std::rc::Rc;
use std::sync::Arc;

use clickup::{CommentBody, Error, PostedComment, Priority, Status, User, UserGroup};
use gpui_kit::{Context, EventEmitter};

use super::{Board, BoardState};
use crate::features::board::done_toggle::toggled_status;
use crate::features::board::state::members::Members;
use crate::features::board::state::notice::Notice;
use crate::features::board::task_edit::{
    ItemResolution, TaskChange, TaskDates, TaskEdit, is_assigned,
};
use crate::services::RuntimeBridge;

/// That ClickUp refused the Comment `body` posted on the Task `task_id`, so that what took it
/// can give it back to edit.
#[derive(Debug, Clone)]
pub struct CommentNotPosted {
    pub task_id: String,
    pub body: CommentBody,
}

impl EventEmitter<CommentNotPosted> for Board {}

impl Board {
    /// The ClickUp user the Session acts for, who writes the Comments posted here.
    pub fn authorized_user(&self) -> &User {
        &self.authorized_user
    }

    /// The User groups the Authorized User belongs to, whose Mentions concern them as a Mention
    /// of them does; none until the Session has read them.
    pub fn user_groups(&self) -> &[UserGroup] {
        &self.user_groups
    }

    /// Takes in the User groups of the Authorized User the Session read. The views draw again
    /// only when they changed.
    pub fn set_user_groups(&mut self, user_groups: Rc<[UserGroup]>, cx: &mut Context<Self>) {
        if !Rc::ptr_eq(&self.user_groups, &user_groups) {
            self.user_groups = user_groups;
            cx.notify();
        }
    }

    /// Every User group of the Workspace of the List, which the composer offers to Mention; none
    /// until the Session has read them.
    pub fn workspace_user_groups(&self) -> &[UserGroup] {
        &self.workspace_user_groups
    }

    /// Takes in every User group of the Workspace the Session read. Nothing draws again: only
    /// the Mention picker reads them, as it opens.
    pub fn set_workspace_user_groups(&mut self, user_groups: Rc<[UserGroup]>) {
        self.workspace_user_groups = user_groups;
    }

    /// The Statuses of the List, in its order, as far as the board is loaded.
    pub fn statuses(&self) -> &[Status] {
        match self.content.get() {
            BoardState::Loaded(content) => &content.statuses,
            BoardState::Loading | BoardState::Failed(_) => &[],
        }
    }

    /// The people the Tasks can be assigned to, once a Task has opened.
    pub fn members(&self) -> Option<&Members> {
        self.members.as_ref()
    }

    /// Whether the Comment `comment_id` was posted here and ClickUp has not answered yet.
    pub fn comment_is_sending(&self, comment_id: &str) -> bool {
        self.selection.is_sending(comment_id)
    }

    /// Whether the Comment `comment_id` was edited here and ClickUp has not saved it yet.
    pub fn comment_is_saving(&self, comment_id: &str) -> bool {
        self.selection.is_saving(comment_id)
    }

    /// Whether the Authorized User may edit the Comment `comment_id` of the selected Task: one
    /// they wrote, that an edit keeps whole, and that no other change is being sent for.
    pub fn can_edit_comment(&self, comment_id: &str) -> bool {
        self.selection.can_edit(comment_id, &self.authorized_user)
    }

    /// Whether the Comment `comment_id` is being deleted, folding away meanwhile.
    pub fn comment_is_deleting(&self, comment_id: &str) -> bool {
        self.selection.is_deleting(comment_id)
    }

    /// Moves the Task `task_id` to the Status `status`, as a drop on its column would.
    pub fn change_status(&mut self, task_id: &str, status: &str, cx: &mut Context<Self>) {
        self.move_task(task_id, status, cx);
        cx.notify();
    }

    /// Marks the Task `task_id` done, or not done when it is: back to the Status it was at
    /// when it was checked here.
    pub fn toggle_done(&mut self, task_id: &str, cx: &mut Context<Self>) {
        let Some(task) = self.task(task_id) else {
            return;
        };
        let statuses = self.statuses();
        let Some(current) = statuses.iter().find(|status| status.name == task.status) else {
            return;
        };
        let before = self.checked_from.get(task_id).map(String::as_str);
        let Some(target) = toggled_status(statuses, current, before).map(str::to_owned) else {
            return;
        };
        if current.is_done() {
            self.checked_from.remove(task_id);
        } else {
            let current = current.name.clone();
            self.checked_from.insert(task_id.to_owned(), current);
        }
        self.change_status(task_id, &target, cx);
    }

    /// Renames the Task `task_id` to `name`, on one line; a blank name leaves it as it is.
    pub fn rename_task(&mut self, task_id: &str, name: &str, cx: &mut Context<Self>) {
        if let Some(change) = TaskChange::rename(name) {
            self.edit_task(task_id, change, cx);
        }
    }

    /// Sets the description of the Task `task_id` to `markdown`, or clears it when `markdown`
    /// is blank.
    pub fn set_description(&mut self, task_id: &str, markdown: &str, cx: &mut Context<Self>) {
        self.edit_task(task_id, TaskChange::describe(markdown), cx);
    }

    /// Sets the priority of the Task `task_id`, or clears it with none.
    pub fn set_priority(
        &mut self,
        task_id: &str,
        priority: Option<Priority>,
        cx: &mut Context<Self>,
    ) {
        self.edit_task(task_id, TaskChange::Priority(priority), cx);
    }

    /// Sets the start and the due date of the Task `task_id`, clearing each that is none.
    pub fn set_dates(&mut self, task_id: &str, dates: TaskDates, cx: &mut Context<Self>) {
        self.edit_task(task_id, TaskChange::Dates(dates), cx);
    }

    /// Assigns the Task `task_id` to `user`, or unassigns them when it is assigned to them.
    pub fn toggle_assignee(&mut self, task_id: &str, user: &User, cx: &mut Context<Self>) {
        let assigned = self
            .task(task_id)
            .is_some_and(|task| is_assigned(task, &user.id));
        let change = if assigned {
            TaskChange::Unassign(user.id.clone())
        } else {
            TaskChange::Assign(user.clone())
        };
        self.edit_task(task_id, change, cx);
    }

    /// Ticks the item `item_id` of the Checklist `checklist_id` of the Task `task_id` off, or
    /// unticks it when it is ticked off.
    pub fn toggle_checklist_item(
        &mut self,
        task_id: &str,
        checklist_id: &str,
        item_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(resolved) = self.task(task_id).and_then(|task| {
            task.checklists
                .iter()
                .find(|checklist| checklist.id == checklist_id)?
                .items
                .iter()
                .find(|item| item.id == item_id)
                .map(|item| item.resolved)
        }) else {
            return;
        };
        let resolution = ItemResolution {
            checklist_id: checklist_id.to_owned(),
            item_id: item_id.to_owned(),
            resolved: !resolved,
        };
        self.edit_task(task_id, TaskChange::ResolveItem(resolution), cx);
    }

    /// Whether the Checklists of the open Task hide the items ticked off.
    pub fn hides_resolved_items(&self) -> bool {
        self.hides_resolved_items
    }

    /// Hides the Checklist items ticked off when `hides`, shows them again otherwise.
    pub fn set_hides_resolved_items(&mut self, hides: bool, cx: &mut Context<Self>) {
        if self.hides_resolved_items != hides {
            self.hides_resolved_items = hides;
            cx.notify();
        }
    }

    /// Makes `change` to the Task `task_id` at once, and asks ClickUp to make it too.
    pub(super) fn edit_task(&mut self, task_id: &str, change: TaskChange, cx: &mut Context<Self>) {
        let BoardState::Loaded(content) = self.content.get_mut() else {
            return;
        };
        let Some(edit) = TaskEdit::apply(content, task_id, change.clone()) else {
            return;
        };
        let number = self.requests.next_number();
        // A read of the board asked before ClickUp answers may still show the Task as it was.
        self.refresh.move_started(task_id);
        let client = Arc::clone(&self.client);
        let task_id = task_id.to_owned();
        let request = RuntimeBridge::load(
            async move {
                // What ClickUp answers with is not read: the change already shows.
                match change {
                    TaskChange::Rename(name) => client.rename_task(&task_id, &name).await.map(drop),
                    TaskChange::Describe(markdown) => {
                        client.set_description(&task_id, &markdown).await.map(drop)
                    }
                    TaskChange::Priority(priority) => {
                        client.set_priority(&task_id, priority).await.map(drop)
                    }
                    TaskChange::Dates(dates) => client
                        .set_dates(&task_id, dates.start, dates.due)
                        .await
                        .map(drop),
                    TaskChange::Assign(user) => client.assign(&task_id, &user.id).await.map(drop),
                    TaskChange::Unassign(user_id) => {
                        client.unassign(&task_id, &user_id).await.map(drop)
                    }
                    TaskChange::ResolveItem(resolution) => client
                        .set_checklist_item_resolved(
                            &resolution.checklist_id,
                            &resolution.item_id,
                            resolution.resolved,
                        )
                        .await
                        .map(drop),
                    TaskChange::TimeEstimate(estimate) => {
                        client.set_time_estimate(&task_id, estimate).await.map(drop)
                    }
                    TaskChange::Points(points) => {
                        client.set_points(&task_id, points).await.map(drop)
                    }
                    TaskChange::AddTag(tag) => client.add_tag(&task_id, &tag.name).await,
                    TaskChange::RemoveTag(name) => client.remove_tag(&task_id, &name).await,
                    TaskChange::SetField(change) => {
                        client
                            .set_custom_field(&task_id, &change.field_id, change.input.as_ref())
                            .await
                    }
                }
            },
            move |board: &mut Self, result, cx| board.finish_edit(number, &edit, result, cx),
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
    }

    /// Keeps the change ClickUp made, or rolls it back with a notice when ClickUp refused it.
    fn finish_edit(
        &mut self,
        number: u64,
        edit: &TaskEdit,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        self.refresh.move_settled(&edit.task_id);
        let Err(error) = result else {
            return;
        };
        Self::take_in_failure(&error, cx);
        if let BoardState::Loaded(content) = self.content.get_mut() {
            edit.roll_back(content);
        }
        let task_name = edit.task_name.clone();
        self.show_notice(Notice::ChangeRefused { task_name, error }, cx);
        cx.notify();
    }

    /// Posts `body` as a Comment of the selected Task, with its Mentions: it shows at once,
    /// sending, while ClickUp takes it. Returns whether it was posted: not blank text, nor while
    /// the Comments are not loaded.
    pub fn post_comment(&mut self, body: &CommentBody, cx: &mut Context<Self>) -> bool {
        let body = body.trimmed();
        if body.is_blank() {
            return false;
        }
        let Some((task_id, local_id)) = self.selection.post_comment(&self.authorized_user, &body)
        else {
            return false;
        };
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let posted_on = task_id.clone();
        let sent = body.clone();
        let request = RuntimeBridge::load(
            async move { client.post_comment(&posted_on, &sent).await },
            move |board: &mut Self, result, cx| {
                board.finish_post(
                    number,
                    PostedText {
                        task_id,
                        local_id,
                        body,
                    },
                    result,
                    cx,
                );
            },
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
        true
    }

    fn finish_post(
        &mut self,
        number: u64,
        posted: PostedText,
        result: Result<PostedComment, Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        let PostedText {
            task_id,
            local_id,
            body,
        } = posted;
        match result {
            Ok(answer) => self
                .selection
                .finish_post(&task_id, &local_id, Some(answer)),
            Err(error) => {
                Self::take_in_failure(&error, cx);
                self.selection.finish_post(&task_id, &local_id, None);
                self.show_notice(Notice::CommentNotPosted { error }, cx);
                cx.emit(CommentNotPosted { task_id, body });
            }
        }
        cx.notify();
    }

    /// Replaces the text of the Comment `comment_id` of the selected Task with `text`: the edit
    /// shows at once while ClickUp saves it, and the old text comes back with a notice when
    /// ClickUp refuses. Blank text, text that changes nothing, or a Comment the Authorized User
    /// may not edit is left alone.
    pub fn edit_comment(&mut self, comment_id: &str, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let Some((task_id, before)) =
            self.selection
                .start_edit(&self.authorized_user, comment_id, text)
        else {
            return;
        };
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let sent = text.to_owned();
        let request = RuntimeBridge::load(
            async move { client.edit_comment(&before, &sent).await },
            {
                let comment_id = comment_id.to_owned();
                move |board: &mut Self, result, cx| {
                    board.finish_comment_edit(number, &task_id, &comment_id, result, cx);
                }
            },
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
    }

    fn finish_comment_edit(
        &mut self,
        number: u64,
        task_id: &str,
        comment_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        self.selection
            .finish_edit(task_id, comment_id, result.is_ok());
        if let Err(error) = result {
            Self::take_in_failure(&error, cx);
            self.show_notice(Notice::CommentNotEdited { error }, cx);
        }
        cx.notify();
    }

    /// Deletes the Comment `comment_id` of the selected Task: it folds away while ClickUp
    /// deletes it, and comes back with a notice when ClickUp refuses.
    pub fn delete_comment(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        let Some(task_id) = self.selection.start_delete(comment_id) else {
            return;
        };
        let number = self.requests.next_number();
        let client = Arc::clone(&self.client);
        let comment_id = comment_id.to_owned();
        let deleted_id = comment_id.clone();
        let request = RuntimeBridge::load(
            async move { client.delete_comment(&deleted_id).await },
            move |board: &mut Self, result, cx| {
                board.finish_delete(number, &task_id, &comment_id, result, cx);
            },
            cx,
        );
        self.requests.send(number, request);
        cx.notify();
    }

    fn finish_delete(
        &mut self,
        number: u64,
        task_id: &str,
        comment_id: &str,
        result: Result<(), Error>,
        cx: &mut Context<Self>,
    ) {
        self.requests.answered(number);
        let deleted = result.is_ok();
        self.selection.finish_delete(task_id, comment_id, deleted);
        if let Err(error) = result {
            Self::take_in_failure(&error, cx);
            self.show_notice(Notice::CommentNotDeleted { error }, cx);
        }
        cx.notify();
    }

    /// Loads the members of the List, unless they are loaded or loading.
    pub fn load_members(&mut self, cx: &mut Context<Self>) {
        if matches!(self.members, Some(Members::Loading | Members::Loaded(_))) {
            return;
        }
        self.members = Some(Members::Loading);
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        self.members_load = Some(RuntimeBridge::load(
            async move { client.list_members(&list_id).await },
            Self::finish_members,
            cx,
        ));
    }

    pub(in crate::features::board::state) fn finish_members(
        &mut self,
        result: Result<Vec<User>, Error>,
        cx: &mut Context<Self>,
    ) {
        self.members = Some(match result {
            Ok(members) => Members::Loaded(members),
            Err(error) => {
                Self::take_in_failure(&error, cx);
                Members::Failed
            }
        });
        self.members_load = None;
        cx.notify();
    }
}

/// A Comment posted here, until ClickUp answers it.
struct PostedText {
    task_id: String,
    local_id: String,
    body: CommentBody,
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Mention, Mentioned, NewestComments};
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::board::fixtures::{status, task, user};
    use crate::features::board::state::{CommentsState, loaded_board};

    /// A board of one Task, `a`, selected, whose Comments have loaded with none.
    fn board_with_task_a(cx: &mut TestAppContext) -> gpui_kit::Entity<Board> {
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        let board = loaded_board(cx, content);
        board.update(cx, |board, cx| {
            board.select_task("a", cx);
            let none = NewestComments {
                comments: Vec::new(),
                older: None,
            };
            board.finish_comments(Ok(none), cx);
        });
        board
    }

    #[test]
    fn a_posted_comment_shows_at_once_as_sending_by_the_authorized_user() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);

        let posted = board.update(&mut cx, |board, cx| {
            board.post_comment(&CommentBody::plain("  On it.  "), cx)
        });

        assert!(posted);
        board.read_with(&cx, |board, _| {
            let CommentsState::Loaded(comments) = board.comments() else {
                panic!("the Comments stay loaded");
            };
            let [comment] = comments.as_slice() else {
                panic!("one Comment shows, got {comments:?}");
            };
            assert_eq!(comment.text, "On it.");
            assert_eq!(comment.author, user("183", "Maya Chen"));
            assert!(board.comment_is_sending(&comment.id));
        });
    }

    #[test]
    fn a_posted_comment_shows_its_mentions_at_once() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);
        let mention = Mention {
            mentioned: Mentioned::User("7".to_owned()),
            name: "Theo".to_owned(),
            range: 1..6,
        };
        let body = CommentBody {
            text: " @Theo, on it. ".to_owned(),
            mentions: vec![mention],
        };

        board.update(&mut cx, |board, cx| board.post_comment(&body, cx));

        let shown = board.read_with(&cx, |board, _| match board.comments() {
            CommentsState::Loaded(comments) => comments
                .first()
                .map(|comment| (comment.text.clone(), comment.mentions.clone())),
            _ => None,
        });
        let expected = Mention {
            mentioned: Mentioned::User("7".to_owned()),
            name: "Theo".to_owned(),
            range: 0..5,
        };
        assert_eq!(shown, Some(("@Theo, on it.".to_owned(), vec![expected])));
    }

    #[test]
    fn blank_text_is_not_posted() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);

        let posted = board.update(&mut cx, |board, cx| {
            board.post_comment(&CommentBody::plain(" \n "), cx)
        });

        assert!(!posted);
    }

    #[test]
    fn a_new_priority_shows_at_once() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.set_priority("a", Some(Priority::Urgent), cx);
        });

        let priority = board.read_with(&cx, |board, _| {
            board.task("a").and_then(|task| task.priority)
        });
        assert_eq!(priority, Some(Priority::Urgent));
    }

    #[test]
    fn a_new_name_shows_at_once() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);

        board.update(&mut cx, |board, cx| board.rename_task("a", " Renamed ", cx));

        let name = board.read_with(&cx, |board, _| {
            board.task("a").map(|task| task.name.clone())
        });
        assert_eq!(name.as_deref(), Some("Renamed"));
    }

    #[test]
    fn a_blank_name_leaves_the_task_named_as_it_was() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);

        board.update(&mut cx, |board, cx| board.rename_task("a", "  ", cx));

        let name = board.read_with(&cx, |board, _| {
            board.task("a").map(|task| task.name.clone())
        });
        assert_eq!(name.as_deref(), Some("Task a"));
    }

    #[test]
    fn a_new_description_shows_at_once() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.set_description("a", "Ship **0.3**", cx);
        });

        let description = board.read_with(&cx, |board, _| {
            board.task("a").and_then(|task| task.description.clone())
        });
        assert_eq!(description.as_deref(), Some("Ship **0.3**"));
    }

    #[test]
    fn toggling_a_checklist_item_ticks_it_off_then_unticks_it() {
        let mut cx = TestAppContext::single();
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![with_checklist(task("a", "to do", 0.))],
        };
        let board = loaded_board(&mut cx, content);
        let resolved = |board: &gpui_kit::Entity<Board>, cx: &TestAppContext| {
            board.read_with(cx, |board, _| {
                board
                    .task("a")
                    .map(|task| task.checklists[0].items[0].resolved)
            })
        };
        let toggle = |board: &mut Board, cx: &mut Context<Board>| {
            board.toggle_checklist_item("a", "c", "i", cx);
        };

        board.update(&mut cx, toggle);
        assert_eq!(resolved(&board, &cx), Some(true));

        board.update(&mut cx, toggle);
        assert_eq!(resolved(&board, &cx), Some(false));
    }

    #[test]
    fn the_resolved_items_show_until_hidden() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);
        let hidden = |board: &gpui_kit::Entity<Board>, cx: &TestAppContext| {
            board.read_with(cx, |board, _| board.hides_resolved_items())
        };
        assert!(!hidden(&board, &cx));

        board.update(&mut cx, |board, cx| {
            board.set_hides_resolved_items(true, cx)
        });

        assert!(hidden(&board, &cx));
    }

    /// `task` with a Checklist "c" of one item "i" not ticked off.
    fn with_checklist(mut task: clickup::Task) -> clickup::Task {
        task.checklists = vec![clickup::Checklist {
            id: "c".to_owned(),
            name: "Review".to_owned(),
            items: vec![clickup::ChecklistItem {
                id: "i".to_owned(),
                name: "Test".to_owned(),
                resolved: false,
                depth: 0,
            }],
        }];
        task
    }

    #[test]
    fn toggling_an_assignee_assigns_then_unassigns_them() {
        let mut cx = TestAppContext::single();
        let board = board_with_task_a(&mut cx);
        let ada = user("1", "Ada");
        let assignees = |board: &gpui_kit::Entity<Board>, cx: &TestAppContext| {
            board.read_with(cx, |board, _| {
                board.task("a").map(|task| task.assignees.len())
            })
        };

        board.update(&mut cx, |board, cx| board.toggle_assignee("a", &ada, cx));
        assert_eq!(assignees(&board, &cx), Some(1));

        board.update(&mut cx, |board, cx| board.toggle_assignee("a", &ada, cx));
        assert_eq!(assignees(&board, &cx), Some(0));
    }
}
