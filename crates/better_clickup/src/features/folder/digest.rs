//! What a tile of the Folder page tells about one List: how many of its Tasks stand at each
//! group of Statuses, which are overdue or assigned to nobody, who works in it, and the first
//! Tasks of each group. Worked out once, off the UI thread, as the board of the List arrives,
//! rather than on every frame a tile draws.

use std::collections::HashSet;
use std::time::SystemTime;

use clickup::{BoardContent, StatusKind, Task, User};
use gpui_kit::SharedString;
use jiff::civil::Date;

use crate::features::board::{DueDate, DueTone};

/// How many Tasks of each group a tile shows by name, at most.
pub const PREVIEWS_PER_GROUP: usize = 3;

/// Where work stands at a Status, as the tiles group the Statuses of every List alike: each
/// List names its own, but each Status is of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusGroup {
    /// The Status work starts at.
    ToDo,
    /// The Statuses between the first and the done ones.
    InProgress,
    /// The done and closed Statuses.
    Done,
}

impl StatusGroup {
    /// Every group, in the order work goes through them.
    pub const ALL: [Self; 3] = [Self::ToDo, Self::InProgress, Self::Done];

    /// The group of a Status of kind `kind`; a Task at a Status its List does not have
    /// counts as to do.
    pub fn of(kind: Option<StatusKind>) -> Self {
        match kind {
            Some(StatusKind::Custom) => Self::InProgress,
            Some(StatusKind::Done | StatusKind::Closed) => Self::Done,
            Some(StatusKind::Open) | None => Self::ToDo,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ToDo => "To do",
            Self::InProgress => "In progress",
            Self::Done => "Done",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::ToDo => 0,
            Self::InProgress => 1,
            Self::Done => 2,
        }
    }
}

/// How far a List is, as its chip names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListPhase {
    /// No Task at all.
    Empty,
    /// Every Task still to do.
    NotStarted,
    InProgress,
    /// Every Task done.
    Done,
}

/// A Task as a tile names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskPreview {
    pub id: String,
    pub custom_id: Option<SharedString>,
    pub name: SharedString,
    /// The label of its due date, for a Task past it.
    pub overdue: Option<SharedString>,
    /// The first person it is assigned to.
    pub assignee: Option<User>,
}

/// The Tasks of a List in one [`StatusGroup`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupDigest {
    pub count: usize,
    /// How many of them are past their due date.
    pub overdue: usize,
    /// The first of them in the order of the board, [`PREVIEWS_PER_GROUP`] at most.
    pub previews: Vec<TaskPreview>,
}

/// What a tile tells about one List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListDigest {
    /// One per [`StatusGroup`], in the order of [`StatusGroup::ALL`].
    groups: [GroupDigest; 3],
    /// How many Tasks not done are assigned to nobody.
    pub unassigned: usize,
    /// Everyone assigned to a Task of the List, each once, in the order they first appear.
    pub assignees: Vec<User>,
    /// The name of the overdue Task that was due first.
    pub oldest_overdue: Option<SharedString>,
}

impl ListDigest {
    /// The digest of the board `content` of a List, on `today`.
    pub fn of(content: &BoardContent, today: Date) -> Self {
        let mut digest = Self::default();
        let mut seen = HashSet::new();
        let mut oldest: Option<(SystemTime, &Task)> = None;
        for task in &content.tasks {
            let group = StatusGroup::of(content.status_of(task).map(|status| status.kind));
            let overdue = group != StatusGroup::Done && is_overdue(task, today);
            if overdue && oldest.is_none_or(|(due, _)| task.due_date.is_some_and(|d| d < due)) {
                oldest = task.due_date.map(|due| (due, task));
            }
            if group != StatusGroup::Done && task.assignees.is_empty() {
                digest.unassigned += 1;
            }
            let users = task.assignees.iter();
            digest
                .assignees
                .extend(users.filter(|user| seen.insert(user.id.clone())).cloned());
            digest.groups[group.index()].take(task, overdue, today);
        }
        digest.oldest_overdue = oldest.map(|(_, task)| task.name.clone().into());
        digest
    }

    pub fn group(&self, group: StatusGroup) -> &GroupDigest {
        &self.groups[group.index()]
    }

    /// How many Tasks are not done.
    pub fn open(&self) -> usize {
        self.group(StatusGroup::ToDo).count + self.group(StatusGroup::InProgress).count
    }

    pub fn done(&self) -> usize {
        self.group(StatusGroup::Done).count
    }

    pub fn total(&self) -> usize {
        self.open() + self.done()
    }

    /// How many Tasks not done are past their due date.
    pub fn overdue(&self) -> usize {
        self.groups.iter().map(|group| group.overdue).sum()
    }

    pub fn phase(&self) -> ListPhase {
        let started = self.group(StatusGroup::InProgress).count + self.done();
        match (self.total(), self.open(), started) {
            (0, _, _) => ListPhase::Empty,
            (_, 0, _) => ListPhase::Done,
            (_, _, 0) => ListPhase::NotStarted,
            _ => ListPhase::InProgress,
        }
    }
}

impl GroupDigest {
    fn take(&mut self, task: &Task, overdue: bool, today: Date) {
        self.count += 1;
        if overdue {
            self.overdue += 1;
        }
        if self.previews.len() < PREVIEWS_PER_GROUP {
            self.previews.push(preview(task, overdue, today));
        }
    }
}

fn preview(task: &Task, overdue: bool, today: Date) -> TaskPreview {
    let overdue = overdue
        .then(|| {
            task.due_date
                .and_then(|due| DueDate::new(due, false, today))
        })
        .flatten()
        .map(|due| due.label);
    TaskPreview {
        id: task.id.clone(),
        custom_id: task.custom_id.clone().map(SharedString::from),
        name: task.name.clone().into(),
        overdue,
        assignee: task.assignees.first().cloned(),
    }
}

/// Whether `task`, not done, is past its due date on `today`.
fn is_overdue(task: &Task, today: Date) -> bool {
    task.due_date
        .and_then(|due| DueDate::new(due, false, today))
        .is_some_and(|due| due.tone == DueTone::Overdue)
}

#[cfg(test)]
pub(super) mod tests {
    use std::time::SystemTime;

    use clickup::{Status, StatusKind, SubtaskProgress, Task, User};
    use jiff::civil::{Date, date};
    use jiff::tz::TimeZone;

    use super::*;

    pub const TODAY: Date = date(2026, 12, 10);

    pub fn user(id: &str) -> User {
        User {
            id: id.to_owned(),
            username: format!("User {id}"),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    pub fn task(id: &str, status: &str) -> Task {
        Task {
            id: id.to_owned(),
            custom_id: None,
            name: format!("Task {id}"),
            status: status.to_owned(),
            order_index: 0.,
            priority: None,
            start_date: None,
            due_date: None,
            assignees: Vec::new(),
            tags: Vec::new(),
            time_estimate: None,
            time_spent: None,
            points: None,
            space_id: None,
            custom_fields: Vec::new(),
            subtasks: SubtaskProgress::default(),
            subtask_list: Vec::new(),
            checklists: Vec::new(),
            description: None,
            markdown_description: None,
            updated_at: None,
            created_at: None,
            creator: None,
            closed_at: None,
            done_at: None,
        }
    }

    /// Noon of `day` on the local calendar, which due dates are read on.
    pub fn noon(day: Date) -> SystemTime {
        let zoned = day
            .at(12, 0, 0, 0)
            .to_zoned_datetime(TimeZone::system())
            .expect("noon exists on the local calendar");
        SystemTime::try_from(zoned).expect("noon of a recent day is a system time")
    }

    pub fn due(mut task: Task, day: Date) -> Task {
        task.due_date = Some(noon(day));
        task
    }

    pub fn assigned(mut task: Task, user: User) -> Task {
        task.assignees.push(user);
        task
    }

    fn status(name: &str, kind: StatusKind) -> Status {
        Status {
            name: name.to_owned(),
            color: None,
            kind,
        }
    }

    pub fn board(tasks: Vec<Task>) -> BoardContent {
        BoardContent {
            statuses: vec![
                status("to do", StatusKind::Open),
                status("doing", StatusKind::Custom),
                status("review", StatusKind::Custom),
                status("shipped", StatusKind::Done),
                status("closed", StatusKind::Closed),
            ],
            tasks,
        }
    }

    #[test]
    fn groups_the_tasks_by_the_kind_of_their_status() {
        let content = board(vec![
            task("a", "to do"),
            task("b", "doing"),
            task("c", "review"),
            task("d", "shipped"),
            task("e", "closed"),
            task("f", "gone"),
        ]);

        let digest = ListDigest::of(&content, TODAY);

        let counts = StatusGroup::ALL.map(|group| digest.group(group).count);
        assert_eq!(counts, [2, 2, 2]);
    }

    #[test]
    fn counts_the_open_tasks_past_their_due_date_as_overdue() {
        let content = board(vec![
            due(task("a", "to do"), date(2026, 12, 9)),
            due(task("b", "doing"), date(2026, 11, 2)),
            due(task("c", "doing"), TODAY),
            due(task("d", "shipped"), date(2026, 12, 1)),
        ]);

        let digest = ListDigest::of(&content, TODAY);

        assert_eq!(digest.overdue(), 2);
    }

    #[test]
    fn names_the_overdue_task_due_first() {
        let content = board(vec![
            due(task("a", "to do"), date(2026, 12, 9)),
            due(task("b", "doing"), date(2026, 11, 2)),
            due(task("c", "shipped"), date(2026, 10, 1)),
        ]);

        let digest = ListDigest::of(&content, TODAY);

        assert_eq!(digest.oldest_overdue.as_deref(), Some("Task b"));
    }

    #[test]
    fn counts_the_open_tasks_assigned_to_nobody() {
        let content = board(vec![
            task("a", "to do"),
            assigned(task("b", "doing"), user("1")),
            task("c", "shipped"),
        ]);

        assert_eq!(ListDigest::of(&content, TODAY).unassigned, 1);
    }

    #[test]
    fn lists_everyone_assigned_once() {
        let content = board(vec![
            assigned(task("a", "to do"), user("2")),
            assigned(assigned(task("b", "doing"), user("1")), user("2")),
        ]);

        let ids: Vec<String> = ListDigest::of(&content, TODAY)
            .assignees
            .into_iter()
            .map(|user| user.id)
            .collect();
        assert_eq!(ids, ["2", "1"]);
    }

    #[test]
    fn previews_the_first_tasks_of_each_group_only() {
        let tasks = (0..5).map(|id| task(&id.to_string(), "to do")).collect();

        let digest = ListDigest::of(&board(tasks), TODAY);

        let previews = &digest.group(StatusGroup::ToDo).previews;
        assert_eq!(previews.len(), PREVIEWS_PER_GROUP);
        assert_eq!(previews[0].id, "0");
    }

    #[test]
    fn a_list_is_done_once_every_task_is() {
        let content = board(vec![task("a", "shipped"), task("b", "closed")]);

        assert_eq!(ListDigest::of(&content, TODAY).phase(), ListPhase::Done);
    }

    #[test]
    fn a_list_with_every_task_to_do_has_not_started() {
        let content = board(vec![task("a", "to do")]);

        assert_eq!(
            ListDigest::of(&content, TODAY).phase(),
            ListPhase::NotStarted
        );
    }

    #[test]
    fn a_list_with_a_task_done_and_one_to_do_is_in_progress() {
        let content = board(vec![task("a", "to do"), task("b", "shipped")]);

        assert_eq!(
            ListDigest::of(&content, TODAY).phase(),
            ListPhase::InProgress
        );
    }

    #[test]
    fn a_list_without_tasks_is_empty() {
        assert_eq!(
            ListDigest::of(&board(Vec::new()), TODAY).phase(),
            ListPhase::Empty
        );
    }
}
