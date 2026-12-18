//! The Tasks of Home, sorted into its buckets by their Due date: what the Tasks assigned to the
//! Authorized User give on a local day. Worked out once, off the UI thread, as a load arrives,
//! rather than on every frame a card draws.

use std::cmp::Reverse;

use clickup::{AssignedTask, AssignedTasksPage};
use gpui_kit::SharedString;
use jiff::civil::Date;

use crate::features::board::{DueTone, due_tone, late_label, local_date};

/// The Tasks of a load of Home: those of its pages not done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeTasks {
    tasks: Vec<AssignedTask>,
}

/// How many of the Tasks due on no date Home lists, of those updated most recently.
const NO_DUE_DATE_SHOWN: usize = 5;

/// The buckets of Home on a local day.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buckets {
    /// The Tasks due before the day, the one due longest ago first.
    pub overdue: Vec<OverdueTask>,
    /// The Tasks due on no date.
    pub no_due_date: NoDueDate,
}

/// The Tasks due on no date: how many there are, and the few updated most recently.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoDueDate {
    /// How many Tasks are due on no date.
    pub count: usize,
    /// The few updated most recently, the most recent first.
    pub latest: Vec<AssignedTask>,
}

/// A Task past its Due date, with how late it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverdueTask {
    pub task: AssignedTask,
    /// Its Due date and how late it is, such as "Dec 9 · 1 day late".
    pub late_label: SharedString,
}

impl HomeTasks {
    /// The Tasks of `pages`, in their order, but for those at a done or closed Status.
    pub fn from_pages(pages: impl IntoIterator<Item = AssignedTasksPage>) -> Self {
        let tasks = pages
            .into_iter()
            .flat_map(|page| page.tasks)
            .filter(|task| !task.status.is_done())
            .collect();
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
        Buckets {
            overdue,
            no_due_date: self.no_due_date(),
        }
    }

    /// The Tasks due on no date.
    fn no_due_date(&self) -> NoDueDate {
        let mut undated: Vec<&AssignedTask> = self
            .tasks
            .iter()
            .filter(|task| task.due_date.is_none())
            .collect();
        // Stable, and a Task never updated sorts as the oldest: among Tasks updated at the same
        // instant, or never, the order ClickUp gave them in holds.
        undated.sort_by_key(|task| Reverse(task.updated_at));
        NoDueDate {
            count: undated.len(),
            latest: undated
                .into_iter()
                .take(NO_DUE_DATE_SHOWN)
                .cloned()
                .collect(),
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

    #[test]
    fn the_same_tasks_sort_again_on_another_day() {
        let tasks = HomeTasks::from_pages([page(vec![due(task("a"), at(TODAY, 9, 0))], true)]);

        let today = tasks.buckets(TODAY);
        let tomorrow = tasks.buckets(date(2026, 12, 11));

        assert_eq!(overdue_ids(&today), Vec::<&str>::new());
        assert_eq!(overdue_ids(&tomorrow), ["a"]);
    }

    #[test]
    fn every_task_due_on_no_date_is_counted() {
        let buckets = buckets_of(vec![
            task("a"),
            due(task("b"), at(TODAY, 9, 0)),
            task("c"),
            due(task("d"), at(date(2026, 12, 1), 9, 0)),
            task("e"),
        ]);

        assert_eq!(buckets.no_due_date.count, 3);
    }

    fn updated(mut task: AssignedTask, instant: SystemTime) -> AssignedTask {
        task.updated_at = Some(instant);
        task
    }

    fn no_due_date_ids(buckets: &Buckets) -> Vec<&str> {
        buckets
            .no_due_date
            .latest
            .iter()
            .map(|task| task.id.as_str())
            .collect()
    }

    #[test]
    fn the_five_tasks_due_on_no_date_updated_most_recently_come_the_most_recent_first() {
        let buckets = buckets_of(vec![
            updated(task("a"), at(date(2026, 12, 3), 9, 0)),
            updated(task("b"), at(date(2026, 12, 9), 9, 0)),
            updated(task("c"), at(date(2026, 11, 20), 9, 0)),
            updated(task("d"), at(TODAY, 8, 0)),
            updated(task("e"), at(date(2026, 12, 9), 17, 30)),
            updated(task("f"), at(date(2026, 10, 1), 9, 0)),
            updated(task("g"), at(date(2026, 12, 5), 9, 0)),
        ]);

        assert_eq!(no_due_date_ids(&buckets), ["d", "e", "b", "g", "a"]);
    }

    #[test]
    fn a_task_never_updated_comes_after_those_updated() {
        let buckets = buckets_of(vec![
            task("never"),
            updated(task("a"), at(date(2026, 12, 1), 9, 0)),
        ]);

        assert_eq!(no_due_date_ids(&buckets), ["a", "never"]);
    }

    #[test]
    fn a_task_with_a_due_date_is_never_among_those_due_on_no_date() {
        let buckets = buckets_of(vec![
            updated(due(task("dated"), at(TODAY, 9, 0)), at(TODAY, 8, 0)),
            updated(task("a"), at(date(2026, 12, 1), 9, 0)),
        ]);

        assert_eq!(no_due_date_ids(&buckets), ["a"]);
    }

    #[test]
    fn the_done_and_closed_tasks_due_on_no_date_are_not_counted() {
        let buckets = buckets_of(vec![
            at_status(task("open"), StatusKind::Open),
            at_status(task("doing"), StatusKind::Custom),
            at_status(task("done"), StatusKind::Done),
            at_status(task("closed"), StatusKind::Closed),
        ]);

        assert_eq!(buckets.no_due_date.count, 2);
    }
}
