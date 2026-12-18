//! The Tasks of Home, sorted into its buckets by their Due date: what the Tasks assigned to the
//! Authorized User give on a local day. Worked out once, off the UI thread, as a load arrives,
//! rather than on every frame a card draws.

use std::collections::HashMap;

use clickup::{AssignedTask, AssignedTasksPage};
use gpui_kit::SharedString;
use jiff::civil::Date;

use crate::features::board::{DueTone, due_tone, late_label, local_date};

/// The Tasks of a load of Home: those of its pages not done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeTasks {
    tasks: Vec<AssignedTask>,
}

/// The buckets of Home on a local day.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buckets {
    /// The Tasks due before the day, the one due longest ago first.
    pub overdue: Vec<OverdueTask>,
}

/// A Task past its Due date, with how late it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverdueTask {
    pub task: AssignedTask,
    /// Its Due date and how late it is, such as "Dec 9 · 1 day late".
    pub late_label: SharedString,
}

impl HomeTasks {
    /// The Tasks of `pages`, in their order, but for those at a done or closed Status. A Subtask
    /// is named with its parent when the pages hold it, at whatever Status.
    pub fn from_pages(pages: impl IntoIterator<Item = AssignedTasksPage>) -> Self {
        let mut tasks: Vec<AssignedTask> = pages.into_iter().flat_map(|page| page.tasks).collect();
        name_parents(&mut tasks);
        tasks.retain(|task| !task.status.is_done());
        Self { tasks }
    }

    /// The buckets of the Tasks on `today`, a local day.
    pub fn buckets(&self, today: Date) -> Buckets {
        let mut overdue: Vec<OverdueTask> = self
            .tasks
            .iter()
            .filter_map(|task| OverdueTask::of(task, today))
            .collect();
        // Stable: Tasks due at the same instant keep the order ClickUp gave them in.
        overdue.sort_by_key(|overdue| overdue.task.due_date);
        Buckets { overdue }
    }
}

/// Names each Subtask of `tasks` with its parent, when `tasks` holds it: ClickUp gives a
/// Subtask the id of its parent alone.
fn name_parents(tasks: &mut [AssignedTask]) {
    let names: HashMap<String, String> = tasks
        .iter()
        .map(|task| (task.id.clone(), task.name.clone()))
        .collect();
    for task in tasks {
        if let Some(name) = task.parent_id.as_ref().and_then(|id| names.get(id)) {
            task.parent_name = Some(name.clone());
        }
    }
}

impl OverdueTask {
    /// `task` as an overdue Task on `today`, unless it is due on no date or not before it.
    fn of(task: &AssignedTask, today: Date) -> Option<Self> {
        let due = local_date(task.due_date?)?;
        (due_tone(due, false, today) == DueTone::Overdue).then(|| Self {
            task: task.clone(),
            late_label: late_label(due, today).into(),
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::time::SystemTime;

    use clickup::{List, Status, StatusKind};
    use jiff::civil::{Date, date};
    use jiff::tz::TimeZone;

    use super::*;

    pub const TODAY: Date = date(2026, 12, 10);

    /// `hour`:`minute` of `day` on the local calendar, which Due dates are read on.
    pub fn at(day: Date, hour: i8, minute: i8) -> SystemTime {
        let zoned = day
            .at(hour, minute, 0, 0)
            .to_zoned_datetime(TimeZone::system())
            .expect("the time exists on the local calendar");
        SystemTime::try_from(zoned).expect("a recent day is a system time")
    }

    fn status(kind: StatusKind) -> Status {
        Status {
            name: format!("{kind:?}"),
            color: None,
            kind,
        }
    }

    /// A Task at an open Status, due on no date.
    pub fn task(id: &str) -> AssignedTask {
        AssignedTask {
            id: id.to_owned(),
            custom_id: None,
            name: format!("Task {id}"),
            status: status(StatusKind::Open),
            priority: None,
            due_date: None,
            due_date_has_time: false,
            list: List {
                id: "900".to_owned(),
                name: "Sprint 14".to_owned(),
                color: None,
            },
            folder: None,
            space_id: None,
            parent_id: None,
            top_level_parent_id: None,
            parent_name: None,
            assignees: Vec::new(),
            updated_at: None,
        }
    }

    pub fn due(mut task: AssignedTask, instant: SystemTime) -> AssignedTask {
        task.due_date = Some(instant);
        task
    }

    fn at_status(mut task: AssignedTask, kind: StatusKind) -> AssignedTask {
        task.status = status(kind);
        task
    }

    /// `task` as a Subtask of the Task `parent_id`.
    fn subtask_of(mut task: AssignedTask, parent_id: &str) -> AssignedTask {
        task.parent_id = Some(parent_id.to_owned());
        task.top_level_parent_id = Some(parent_id.to_owned());
        task
    }

    pub fn page(tasks: Vec<AssignedTask>, is_last: bool) -> AssignedTasksPage {
        AssignedTasksPage { tasks, is_last }
    }

    /// The buckets on [`TODAY`] of the Tasks of one page.
    fn buckets_of(tasks: Vec<AssignedTask>) -> Buckets {
        HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY)
    }

    fn overdue_ids(buckets: &Buckets) -> Vec<&str> {
        buckets
            .overdue
            .iter()
            .map(|overdue| overdue.task.id.as_str())
            .collect()
    }

    #[test]
    fn a_task_due_at_the_end_of_yesterday_is_overdue() {
        let yesterday = date(2026, 12, 9);

        let buckets = buckets_of(vec![due(task("a"), at(yesterday, 23, 59))]);

        assert_eq!(overdue_ids(&buckets), ["a"]);
    }

    #[test]
    fn a_task_due_at_the_start_of_today_is_not_overdue() {
        let buckets = buckets_of(vec![due(task("a"), at(TODAY, 0, 0))]);

        assert_eq!(overdue_ids(&buckets), Vec::<&str>::new());
    }

    #[test]
    fn a_task_due_on_no_date_is_not_overdue() {
        let buckets = buckets_of(vec![task("a")]);

        assert_eq!(overdue_ids(&buckets), Vec::<&str>::new());
    }

    #[test]
    fn the_overdue_tasks_come_the_one_due_longest_ago_first() {
        let buckets = buckets_of(vec![
            due(task("a"), at(date(2026, 12, 9), 9, 0)),
            due(task("b"), at(date(2026, 11, 2), 9, 0)),
            due(task("c"), at(date(2026, 12, 9), 8, 0)),
            due(task("d"), at(date(2025, 12, 31), 18, 0)),
        ]);

        assert_eq!(overdue_ids(&buckets), ["d", "b", "c", "a"]);
    }

    #[test]
    fn the_tasks_of_every_page_are_sorted() {
        let first = page(vec![due(task("a"), at(date(2026, 12, 8), 9, 0))], false);
        let last = page(vec![due(task("b"), at(date(2026, 12, 1), 9, 0))], true);

        let buckets = HomeTasks::from_pages([first, last]).buckets(TODAY);

        assert_eq!(overdue_ids(&buckets), ["b", "a"]);
    }

    #[test]
    fn the_done_and_closed_tasks_are_left_out() {
        let past = at(date(2026, 12, 1), 9, 0);

        let buckets = buckets_of(vec![
            due(at_status(task("open"), StatusKind::Open), past),
            due(at_status(task("doing"), StatusKind::Custom), past),
            due(at_status(task("done"), StatusKind::Done), past),
            due(at_status(task("closed"), StatusKind::Closed), past),
        ]);

        assert_eq!(overdue_ids(&buckets), ["open", "doing"]);
    }

    #[test]
    fn an_overdue_task_says_how_late_it_is() {
        let buckets = buckets_of(vec![due(task("a"), at(date(2026, 12, 9), 9, 0))]);

        let labels: Vec<&str> = buckets
            .overdue
            .iter()
            .map(|overdue| overdue.late_label.as_ref())
            .collect();
        assert_eq!(labels, ["Dec 9 · 1 day late"]);
    }

    /// The name of the parent of each overdue Task, in their order.
    fn overdue_parent_names(buckets: &Buckets) -> Vec<Option<&str>> {
        buckets
            .overdue
            .iter()
            .map(|overdue| overdue.task.parent_name.as_deref())
            .collect()
    }

    #[test]
    fn a_subtask_is_sorted_by_its_own_due_date_and_named_with_its_parent() {
        let parent = task("a");
        let subtask = due(subtask_of(task("b"), "a"), at(date(2026, 12, 9), 9, 0));

        let buckets = buckets_of(vec![parent, subtask]);

        assert_eq!(overdue_ids(&buckets), ["b"]);
        assert_eq!(overdue_parent_names(&buckets), [Some("Task a")]);
    }

    #[test]
    fn a_subtask_is_named_with_a_parent_loaded_on_another_page() {
        let subtask = due(subtask_of(task("b"), "a"), at(date(2026, 12, 9), 9, 0));
        let first = page(vec![subtask], false);
        let last = page(vec![task("a")], true);

        let buckets = HomeTasks::from_pages([first, last]).buckets(TODAY);

        assert_eq!(overdue_parent_names(&buckets), [Some("Task a")]);
    }

    #[test]
    fn a_subtask_is_named_with_its_parent_at_a_done_status() {
        let parent = at_status(task("a"), StatusKind::Done);
        let subtask = due(subtask_of(task("b"), "a"), at(date(2026, 12, 9), 9, 0));

        let buckets = buckets_of(vec![parent, subtask]);

        assert_eq!(overdue_parent_names(&buckets), [Some("Task a")]);
    }

    #[test]
    fn a_subtask_whose_parent_is_not_loaded_has_no_parent_name() {
        let subtask = due(subtask_of(task("b"), "a"), at(date(2026, 12, 9), 9, 0));

        let buckets = buckets_of(vec![subtask]);

        assert_eq!(overdue_ids(&buckets), ["b"]);
        assert_eq!(overdue_parent_names(&buckets), [None]);
    }

    #[test]
    fn the_same_tasks_sort_again_on_another_day() {
        let tasks = HomeTasks::from_pages([page(vec![due(task("a"), at(TODAY, 9, 0))], true)]);

        let today = tasks.buckets(TODAY);
        let tomorrow = tasks.buckets(date(2026, 12, 11));

        assert_eq!(overdue_ids(&today), Vec::<&str>::new());
        assert_eq!(overdue_ids(&tomorrow), ["a"]);
    }
}
