//! Changing the name, the description, the priority, the dates, the assignees, the time estimate,
//! the Sprint points, the tags, a Custom Field or a Checklist item of a Task on the board, before
//! ClickUp confirms it: the change shows at once, then stays, or rolls back if ClickUp refuses it.

use std::time::{Duration, SystemTime};

use clickup::{BoardContent, ChecklistItem, CustomField, FieldValue, Priority, Tag, Task, User};

use super::field_edit::FieldChange;

/// A change the user makes to a Task, other than its Status (see `task_move.rs`).
#[derive(Debug, Clone, PartialEq)]
pub enum TaskChange {
    /// Renames the Task: a name made with [`TaskChange::rename`], never blank.
    Rename(String),
    /// Sets the description in Markdown, made with [`TaskChange::describe`], or clears it when
    /// empty.
    Describe(String),
    /// Sets the priority, or clears it with none.
    Priority(Option<Priority>),
    /// Sets the start and the due date, clearing each that is none.
    Dates(TaskDates),
    /// Adds the user to the assignees.
    Assign(User),
    /// Removes the user, by their id, from the assignees.
    Unassign(String),
    /// Ticks an item of a Checklist off, or unticks it.
    ResolveItem(ItemResolution),
    /// Sets how long the Task should take, or clears the estimate with none.
    TimeEstimate(Option<Duration>),
    /// Sets the Sprint points, or clears them with none.
    Points(Option<f64>),
    /// Gives the Task this tag.
    AddTag(Tag),
    /// Takes the tag of this name off the Task.
    RemoveTag(String),
    /// Sets a Custom Field of the Task, or clears it.
    SetField(FieldChange),
}

impl TaskChange {
    /// Renames the Task to `name` on one line, without the spaces around it; none for a blank
    /// name, which a Task cannot have.
    pub fn rename(name: &str) -> Option<Self> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        (!name.is_empty()).then_some(Self::Rename(name))
    }

    /// Sets the description to `markdown`, without the blank lines and spaces it ends with;
    /// clears it when `markdown` is blank.
    pub fn describe(markdown: &str) -> Self {
        let markdown = markdown.trim_end();
        let markdown = if markdown.trim_start().is_empty() {
            ""
        } else {
            markdown
        };
        Self::Describe(markdown.to_owned())
    }

    /// Whether `task` holds what the change sets: still as the change left it.
    pub fn holds(&self, task: &Task) -> bool {
        match self {
            Self::Rename(name) => task.name == *name,
            Self::Describe(markdown) => {
                editable_description(task).unwrap_or_default() == markdown.as_str()
            }
            Self::Priority(priority) => task.priority == *priority,
            Self::Dates(dates) => TaskDates::of(task) == *dates,
            Self::Assign(user) => is_assigned(task, &user.id),
            Self::Unassign(user_id) => !is_assigned(task, user_id),
            Self::ResolveItem(resolution) => task
                .checklists
                .iter()
                .filter(|checklist| checklist.id == resolution.checklist_id)
                .flat_map(|checklist| &checklist.items)
                .any(|item| item.id == resolution.item_id && item.resolved == resolution.resolved),
            Self::TimeEstimate(estimate) => task.time_estimate == *estimate,
            Self::Points(points) => task.points == *points,
            Self::AddTag(tag) => has_tag(task, &tag.name),
            Self::RemoveTag(name) => !has_tag(task, name),
            Self::SetField(change) => task
                .custom_fields
                .iter()
                .any(|field| field.id == change.field_id && field.value == change.value),
        }
    }
}

/// The description of `task` as the user edits it: in Markdown, or as plain text when ClickUp
/// did not send the Markdown; none when it has none.
pub fn editable_description(task: &Task) -> Option<&str> {
    task.markdown_description
        .as_deref()
        .or(task.description.as_deref())
}

/// The description of a Task, as plain text and in Markdown.
#[derive(Debug, Clone, PartialEq)]
struct Description {
    plain: Option<String>,
    markdown: Option<String>,
}

impl Description {
    fn of(task: &Task) -> Self {
        Self {
            plain: task.description.clone(),
            markdown: task.markdown_description.clone(),
        }
    }

    fn set_on(self, task: &mut Task) {
        task.description = self.plain;
        task.markdown_description = self.markdown;
    }
}

/// The start and the due date of a Task, each none when it has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TaskDates {
    pub start: Option<SystemTime>,
    pub due: Option<SystemTime>,
}

impl TaskDates {
    pub fn of(task: &Task) -> Self {
        Self {
            start: task.start_date,
            due: task.due_date,
        }
    }

    fn set_on(self, task: &mut Task) {
        task.start_date = self.start;
        task.due_date = self.due;
    }
}

/// Which item of which Checklist to tick off when `resolved`, or untick otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemResolution {
    pub checklist_id: String,
    pub item_id: String,
    pub resolved: bool,
}

/// A change of a Task shown on the board and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskEdit {
    pub task_id: String,
    /// The name of the Task when it changed, to tell which one ClickUp refused to change even
    /// once the board no longer has it.
    pub task_name: String,
    /// What the change did, which tells how to undo it.
    done: Done,
}

#[derive(Debug, Clone, PartialEq)]
enum Done {
    Renamed {
        from: String,
        to: String,
    },
    Described {
        from: Description,
        to: Option<String>,
    },
    Priority {
        from: Option<Priority>,
        to: Option<Priority>,
    },
    Dates {
        from: TaskDates,
        to: TaskDates,
    },
    Assigned(User),
    /// The user was removed from the place `at` among the assignees.
    Unassigned {
        user: User,
        at: usize,
    },
    Resolved(ItemResolution),
    TimeEstimate {
        from: Option<Duration>,
        to: Option<Duration>,
    },
    Points {
        from: Option<f64>,
        to: Option<f64>,
    },
    /// The name of the tag given.
    TagAdded(String),
    /// The tag was taken off from the place `at` among the tags.
    TagRemoved {
        tag: Tag,
        at: usize,
    },
    Field {
        field_id: String,
        from: Option<FieldValue>,
        to: Option<FieldValue>,
    },
}

impl TaskEdit {
    /// Makes `change` to the Task `task_id` at once. Nothing changes, and there is nothing to
    /// confirm, when the board has no such Task or the change would leave it as it is.
    pub fn apply(content: &mut BoardContent, task_id: &str, change: TaskChange) -> Option<Self> {
        let task = content.task_mut(task_id)?;
        // Named as it was, so that a refused rename names the Task the user knew.
        let task_name = task.name.clone();
        let done = match change {
            TaskChange::Rename(to) => {
                if task.name == to {
                    return None;
                }
                let from = std::mem::replace(&mut task.name, to.clone());
                Done::Renamed { from, to }
            }
            TaskChange::Describe(to) => {
                let to = (!to.is_empty()).then_some(to);
                if editable_description(task) == to.as_deref() {
                    return None;
                }
                let from = Description::of(task);
                // The plain text shows the Markdown as it is until ClickUp is read again.
                Description {
                    plain: to.clone(),
                    markdown: to.clone(),
                }
                .set_on(task);
                Done::Described { from, to }
            }
            TaskChange::Priority(to) => {
                let from = std::mem::replace(&mut task.priority, to);
                (from != to).then_some(Done::Priority { from, to })?
            }
            TaskChange::Dates(to) => {
                let from = TaskDates::of(task);
                to.set_on(task);
                (from != to).then_some(Done::Dates { from, to })?
            }
            TaskChange::Assign(user) => {
                if is_assigned(task, &user.id) {
                    return None;
                }
                task.assignees.push(user.clone());
                Done::Assigned(user)
            }
            TaskChange::Unassign(user_id) => {
                let at = task.assignees.iter().position(|user| user.id == user_id)?;
                Done::Unassigned {
                    user: task.assignees.remove(at),
                    at,
                }
            }
            TaskChange::ResolveItem(resolution) => {
                let item = checklist_item(task, &resolution)?;
                if item.resolved == resolution.resolved {
                    return None;
                }
                item.resolved = resolution.resolved;
                Done::Resolved(resolution)
            }
            TaskChange::TimeEstimate(to) => {
                let from = std::mem::replace(&mut task.time_estimate, to);
                (from != to).then_some(Done::TimeEstimate { from, to })?
            }
            TaskChange::Points(to) => {
                let from = std::mem::replace(&mut task.points, to);
                (from != to).then_some(Done::Points { from, to })?
            }
            TaskChange::AddTag(tag) => {
                if has_tag(task, &tag.name) {
                    return None;
                }
                let name = tag.name.clone();
                task.tags.push(tag);
                Done::TagAdded(name)
            }
            TaskChange::RemoveTag(name) => {
                let at = task.tags.iter().position(|tag| tag.name == name)?;
                Done::TagRemoved {
                    tag: task.tags.remove(at),
                    at,
                }
            }
            TaskChange::SetField(change) => {
                let field = custom_field(task, &change.field_id)?;
                if field.value == change.value {
                    return None;
                }
                let from = std::mem::replace(&mut field.value, change.value.clone());
                Done::Field {
                    field_id: change.field_id,
                    from,
                    to: change.value,
                }
            }
        };
        Some(Self {
            task_id: task_id.to_owned(),
            task_name,
            done,
        })
    }

    /// The change that sets back what this one changed, as its Undo toast does; none for a
    /// Custom Field, whose former value cannot be sent back as it was read.
    pub fn undoing(&self) -> Option<TaskChange> {
        let change = match &self.done {
            Done::Renamed { from, .. } => TaskChange::Rename(from.clone()),
            Done::Described { from, .. } => TaskChange::describe(
                from.markdown
                    .as_deref()
                    .or(from.plain.as_deref())
                    .unwrap_or_default(),
            ),
            Done::Priority { from, .. } => TaskChange::Priority(*from),
            Done::Dates { from, .. } => TaskChange::Dates(*from),
            Done::Assigned(user) => TaskChange::Unassign(user.id.clone()),
            Done::Unassigned { user, .. } => TaskChange::Assign(user.clone()),
            Done::Resolved(resolution) => TaskChange::ResolveItem(ItemResolution {
                resolved: !resolution.resolved,
                ..resolution.clone()
            }),
            Done::TimeEstimate { from, .. } => TaskChange::TimeEstimate(*from),
            Done::Points { from, .. } => TaskChange::Points(*from),
            Done::TagAdded(name) => TaskChange::RemoveTag(name.clone()),
            Done::TagRemoved { tag, .. } => TaskChange::AddTag(tag.clone()),
            Done::Field { .. } => return None,
        };
        Some(change)
    }

    /// Undoes the change, after ClickUp refused it. Returns whether it was undone: a Task
    /// changed again since keeps what that later change made of it.
    pub fn roll_back(&self, content: &mut BoardContent) -> bool {
        let Some(task) = content.task_mut(&self.task_id) else {
            return false;
        };
        match &self.done {
            Done::Renamed { from, to } if task.name == *to => task.name.clone_from(from),
            Done::Described { from, to } if task.markdown_description == *to => {
                from.clone().set_on(task);
            }
            Done::Priority { from, to } if task.priority == *to => task.priority = *from,
            Done::Dates { from, to } if TaskDates::of(task) == *to => from.set_on(task),
            Done::Assigned(user) if is_assigned(task, &user.id) => {
                task.assignees.retain(|assignee| assignee.id != user.id);
            }
            Done::Unassigned { user, at } if !is_assigned(task, &user.id) => {
                let at = (*at).min(task.assignees.len());
                task.assignees.insert(at, user.clone());
            }
            Done::Resolved(resolution) => match checklist_item(task, resolution) {
                Some(item) if item.resolved == resolution.resolved => {
                    item.resolved = !resolution.resolved;
                }
                _ => return false,
            },
            Done::TimeEstimate { from, to } if task.time_estimate == *to => {
                task.time_estimate = *from;
            }
            Done::Points { from, to } if task.points == *to => task.points = *from,
            Done::TagAdded(name) if has_tag(task, name) => {
                task.tags.retain(|tag| tag.name != *name);
            }
            Done::TagRemoved { tag, at } if !has_tag(task, &tag.name) => {
                let at = (*at).min(task.tags.len());
                task.tags.insert(at, tag.clone());
            }
            Done::Field { field_id, from, to } => match custom_field(task, field_id) {
                Some(field) if field.value == *to => field.value.clone_from(from),
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// The Custom Field `field_id` of `task`, if it still has it.
fn custom_field<'a>(task: &'a mut Task, field_id: &str) -> Option<&'a mut CustomField> {
    task.custom_fields
        .iter_mut()
        .find(|field| field.id == field_id)
}

/// The item of `task` that `resolution` names, if the Task still has it.
fn checklist_item<'a>(
    task: &'a mut Task,
    resolution: &ItemResolution,
) -> Option<&'a mut ChecklistItem> {
    task.checklists
        .iter_mut()
        .find(|checklist| checklist.id == resolution.checklist_id)?
        .items
        .iter_mut()
        .find(|item| item.id == resolution.item_id)
}

/// Whether `task` has the tag named `name`.
pub fn has_tag(task: &Task, name: &str) -> bool {
    task.tags.iter().any(|tag| tag.name == name)
}

/// Whether the user `user_id` is among the assignees of `task`.
pub fn is_assigned(task: &Task, user_id: &str) -> bool {
    task.assignees.iter().any(|user| user.id == user_id)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clickup::Checklist;

    use super::*;
    use crate::features::board::fixtures::{status, task, user, with_subtasks};

    /// A tag of the Space without a colour.
    fn tag(name: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            foreground: None,
            background: None,
        }
    }

    /// A board of one Task, "a", of normal priority, assigned to Ada and Alan, with a Checklist
    /// "c" of one item "i" not ticked off.
    fn board() -> BoardContent {
        let mut a = task("a", "to do", 1.);
        a.priority = Some(Priority::Normal);
        a.assignees = vec![user("1", "Ada"), user("2", "Alan")];
        a.tags = vec![tag("bug"), tag("ui")];
        a.time_estimate = Some(Duration::from_secs(3_600));
        a.points = Some(3.);
        a.custom_fields = vec![notes_field()];
        a.checklists = vec![Checklist {
            id: "c".to_owned(),
            name: "Review".to_owned(),
            items: vec![ChecklistItem {
                id: "i".to_owned(),
                name: "Test".to_owned(),
                resolved: false,
                depth: 0,
            }],
        }];
        BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![a],
        }
    }

    fn task_a(content: &BoardContent) -> &Task {
        &content.tasks[0]
    }

    /// A text field "notes" that reads "Old".
    fn notes_field() -> CustomField {
        CustomField {
            id: "notes".to_owned(),
            name: "Notes".to_owned(),
            kind: clickup::FieldKind::Text,
            value: Some(FieldValue::Text("Old".to_owned())),
        }
    }

    /// Sets the field "notes" to `text`, or clears it with none.
    fn set_notes(text: Option<&str>) -> TaskChange {
        TaskChange::SetField(FieldChange {
            field_id: "notes".to_owned(),
            value: text.map(|text| FieldValue::Text(text.to_owned())),
            input: text.map(|text| clickup::FieldInput::Text(text.to_owned())),
        })
    }

    #[test]
    fn shows_the_new_value_of_a_custom_field_at_once() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", set_notes(Some("New")));

        assert_eq!(
            task_a(&content).custom_fields[0].value,
            Some(FieldValue::Text("New".to_owned()))
        );
    }

    #[test]
    fn leaves_a_custom_field_set_to_what_it_holds_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", set_notes(Some("Old")));

        assert_eq!(edit, None);
    }

    fn assignee_ids(content: &BoardContent) -> Vec<&str> {
        task_a(content)
            .assignees
            .iter()
            .map(|user| user.id.as_str())
            .collect()
    }

    #[test]
    fn shows_the_new_priority_at_once() {
        let mut content = board();

        let edit = TaskEdit::apply(
            &mut content,
            "a",
            TaskChange::Priority(Some(Priority::Urgent)),
        );

        assert!(edit.is_some());
        assert_eq!(task_a(&content).priority, Some(Priority::Urgent));
    }

    #[test]
    fn changes_the_priority_of_a_subtask_under_its_parent() {
        let mut content = board();
        content.tasks[0] = with_subtasks(content.tasks[0].clone(), &[("s", status("to do"))]);

        TaskEdit::apply(
            &mut content,
            "s",
            TaskChange::Priority(Some(Priority::High)),
        )
        .expect("the Subtask changes");

        let subtask = &task_a(&content).subtask_list[0].task;
        assert_eq!(subtask.priority, Some(Priority::High));
    }

    #[test]
    fn leaves_a_priority_set_to_what_it_is_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(
            &mut content,
            "a",
            TaskChange::Priority(Some(Priority::Normal)),
        );

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn changes_nothing_on_a_task_the_board_does_not_have() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "z", TaskChange::Priority(None));

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    /// Starts `start` and is due `due` days after the epoch.
    fn dates(start: Option<u64>, due: Option<u64>) -> TaskDates {
        let day = |days: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(days * 86_400);
        TaskDates {
            start: start.map(day),
            due: due.map(day),
        }
    }

    #[test]
    fn shows_the_new_dates_at_once() {
        let mut content = board();
        let to = dates(Some(3), Some(9));

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Dates(to));

        assert!(edit.is_some());
        assert_eq!(TaskDates::of(task_a(&content)), to);
    }

    #[test]
    fn leaves_dates_set_to_what_they_are_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Dates(TaskDates::default()));

        assert_eq!(edit, None);
    }

    #[test]
    fn adds_an_assignee_after_the_others() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::Assign(user("3", "Grace")));

        assert_eq!(assignee_ids(&content), ["1", "2", "3"]);
    }

    #[test]
    fn does_not_assign_someone_twice() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Assign(user("1", "Ada")));

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn removes_an_assignee() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::Unassign("1".to_owned()));

        assert_eq!(assignee_ids(&content), ["2"]);
    }

    /// Ticks the item "i" of the Checklist "c" off when `resolved`, unticks it otherwise.
    fn resolve(resolved: bool) -> TaskChange {
        TaskChange::ResolveItem(ItemResolution {
            checklist_id: "c".to_owned(),
            item_id: "i".to_owned(),
            resolved,
        })
    }

    fn item_resolved(content: &BoardContent) -> bool {
        task_a(content).checklists[0].items[0].resolved
    }

    #[test]
    fn ticks_a_checklist_item_off_at_once() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", resolve(true));

        assert!(edit.is_some());
        assert!(item_resolved(&content));
    }

    #[test]
    fn leaves_an_item_ticked_to_what_it_is_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", resolve(false));

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn changes_nothing_for_an_item_the_task_does_not_have() {
        let mut content = board();
        let change = TaskChange::ResolveItem(ItemResolution {
            checklist_id: "c".to_owned(),
            item_id: "gone".to_owned(),
            resolved: true,
        });

        let edit = TaskEdit::apply(&mut content, "a", change);

        assert_eq!(edit, None);
        assert_eq!(content, board());
    }

    #[test]
    fn a_new_name_is_kept_on_one_line_without_the_spaces_around_it() {
        let change = TaskChange::rename("  Ship the\n release   notes ");

        assert_eq!(
            change,
            Some(TaskChange::Rename("Ship the release notes".to_owned()))
        );
    }

    #[test]
    fn a_blank_name_is_no_change() {
        assert_eq!(TaskChange::rename(" \n "), None);
    }

    #[test]
    fn shows_the_new_name_at_once() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::Rename("Renamed".to_owned()));

        assert_eq!(task_a(&content).name, "Renamed");
    }

    #[test]
    fn a_refused_rename_names_the_task_as_it_was() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Rename("Renamed".to_owned()));

        assert_eq!(edit.map(|edit| edit.task_name), Some("Task a".to_owned()));
    }

    #[test]
    fn leaves_a_name_set_to_what_it_is_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Rename("Task a".to_owned()));

        assert_eq!(edit, None);
    }

    #[test]
    fn a_new_description_shows_at_once_as_its_markdown() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::describe("Ship **0.3**\n\n"));

        assert_eq!(editable_description(task_a(&content)), Some("Ship **0.3**"));
    }

    #[test]
    fn a_blank_description_clears_it() {
        let mut content = board();
        content.tasks[0].description = Some("Notes".to_owned());

        TaskEdit::apply(&mut content, "a", TaskChange::describe(" \n"));

        assert_eq!(task_a(&content).description, None);
    }

    #[test]
    fn leaves_a_description_set_to_what_it_is_alone() {
        let mut content = board();
        content.tasks[0].markdown_description = Some("Ship **0.3**".to_owned());

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::describe("Ship **0.3**"));

        assert_eq!(edit, None);
    }

    #[test]
    fn the_markdown_is_edited_rather_than_the_plain_text_when_clickup_sent_it() {
        let mut task = task("a", "to do", 1.);
        task.description = Some("Ship 0.3".to_owned());
        task.markdown_description = Some("Ship **0.3**".to_owned());

        assert_eq!(editable_description(&task), Some("Ship **0.3**"));
    }

    #[test]
    fn rolls_back_each_kind_of_change() {
        let changes = [
            TaskChange::Rename("Renamed".to_owned()),
            TaskChange::describe("Notes"),
            TaskChange::Priority(None),
            TaskChange::Dates(dates(None, Some(4))),
            TaskChange::Assign(user("3", "Grace")),
            TaskChange::Unassign("1".to_owned()),
            resolve(true),
            TaskChange::TimeEstimate(None),
            TaskChange::Points(Some(5.)),
            TaskChange::AddTag(tag("docs")),
            TaskChange::RemoveTag("bug".to_owned()),
            set_notes(None),
        ];
        for change in changes {
            let mut content = board();
            let edit =
                TaskEdit::apply(&mut content, "a", change.clone()).expect("the Task changes");

            let rolled_back = edit.roll_back(&mut content);

            assert!(rolled_back, "{change:?}");
            assert_eq!(content, board(), "{change:?}");
        }
    }

    #[test]
    fn shows_the_new_estimate_and_points_at_once() {
        let mut content = board();
        let estimate = Some(Duration::from_secs(9_000));

        TaskEdit::apply(&mut content, "a", TaskChange::TimeEstimate(estimate));
        TaskEdit::apply(&mut content, "a", TaskChange::Points(None));

        assert_eq!(
            (task_a(&content).time_estimate, task_a(&content).points),
            (estimate, None)
        );
    }

    #[test]
    fn leaves_points_set_to_what_they_are_alone() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::Points(Some(3.)));

        assert_eq!(edit, None);
    }

    #[test]
    fn adds_a_tag_after_the_others_and_removes_one() {
        let mut content = board();

        TaskEdit::apply(&mut content, "a", TaskChange::AddTag(tag("docs")));
        TaskEdit::apply(&mut content, "a", TaskChange::RemoveTag("bug".to_owned()));

        assert_eq!(task_a(&content).tags, [tag("ui"), tag("docs")]);
    }

    #[test]
    fn does_not_give_a_tag_twice() {
        let mut content = board();

        let edit = TaskEdit::apply(&mut content, "a", TaskChange::AddTag(tag("ui")));

        assert_eq!(edit, None);
    }

    #[test]
    fn the_undoing_of_a_change_sets_back_what_it_changed() {
        let changes = [
            TaskChange::Priority(None),
            TaskChange::Dates(dates(None, Some(4))),
            TaskChange::Assign(user("3", "Grace")),
            TaskChange::Unassign("1".to_owned()),
            TaskChange::AddTag(tag("docs")),
            TaskChange::RemoveTag("bug".to_owned()),
        ];
        for change in changes {
            let mut content = board();
            let edit =
                TaskEdit::apply(&mut content, "a", change.clone()).expect("the Task changes");
            let undoing = edit.undoing().expect("the change can be undone");

            TaskEdit::apply(&mut content, "a", undoing.clone());

            assert!(undoing.holds(task_a(&content)), "{change:?}");
            assert!(!change.holds(task_a(&content)), "{change:?}");
        }
    }

    #[test]
    fn a_change_holds_until_the_task_changes_again() {
        let mut content = board();
        let urgent = TaskChange::Priority(Some(Priority::Urgent));
        TaskEdit::apply(&mut content, "a", urgent.clone());
        assert!(urgent.holds(task_a(&content)));

        TaskEdit::apply(&mut content, "a", TaskChange::Priority(Some(Priority::Low)));

        assert!(!urgent.holds(task_a(&content)));
    }

    #[test]
    fn leaves_a_task_changed_again_since_as_the_later_change_made_it() {
        let mut content = board();
        let first = TaskEdit::apply(
            &mut content,
            "a",
            TaskChange::Priority(Some(Priority::High)),
        )
        .expect("the priority changes");
        TaskEdit::apply(&mut content, "a", TaskChange::Priority(Some(Priority::Low)))
            .expect("the priority changes again");

        let rolled_back = first.roll_back(&mut content);

        assert!(!rolled_back);
        assert_eq!(task_a(&content).priority, Some(Priority::Low));
    }
}
