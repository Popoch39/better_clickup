//! The Tasks of Home, sorted into its buckets by their Due date: what the Tasks assigned to the
//! Authorized User give on a local day. Worked out once, off the UI thread, as a load arrives,
//! rather than on every frame a card draws.

use std::cmp::Reverse;
use std::collections::HashMap;

use clickup::{AssignedTask, AssignedTasksPage, Priority};
use gpui_kit::SharedString;
use jiff::ZonedDateTime;
use jiff::civil::Date;

use crate::features::board::{DueTone, due_tone, late_label, local_date};
use crate::format::clock_label;

/// How many days after today Upcoming shows.
const UPCOMING_DAYS: usize = 7;
/// How many of the Tasks due on no date Home lists, of those updated most recently.
const NO_DUE_DATE_SHOWN: usize = 5;

/// The Tasks of a load of Home: those of its pages not done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeTasks {
    tasks: Vec<AssignedTask>,
}

/// The buckets of Home on a local day.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buckets {
    /// The Tasks due on the day, the most urgent first.
    pub today: Vec<TodayTask>,
    /// The Tasks due before the day, the one due longest ago first.
    pub overdue: Vec<OverdueTask>,
    /// The seven days after the day, each with the Tasks due on it, the most urgent first.
    pub upcoming: Vec<UpcomingDay>,
    /// The Tasks due on no date.
    pub no_due_date: NoDueDate,
}

/// A Task due on the day of the buckets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayTask {
    pub task: AssignedTask,
    /// When on the day it is due: its time when it has one, else "Today".
    pub due_label: SharedString,
}

/// A day of the strip of the days after the day of the buckets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingDay {
    pub day: Date,
    /// The day of the week, such as "Fri".
    pub weekday: SharedString,
    /// The day of the month, such as "11".
    pub day_number: SharedString,
    /// The Tasks due on the day, the most urgent first.
    pub tasks: Vec<AssignedTask>,
}

impl Buckets {
    /// How many Tasks the upcoming days hold.
    pub fn upcoming_count(&self) -> usize {
        self.upcoming.iter().map(|day| day.tasks.len()).sum()
    }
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
        let upcoming = upcoming_days(today)
            .map(|day| UpcomingDay::of(day, self.due_on(day)))
            .collect();
        Buckets {
            today: self.due_on(today).into_iter().map(TodayTask::of).collect(),
            overdue,
            upcoming,
            no_due_date: self.no_due_date(),
        }
    }

    /// The Tasks due on `day`, the most urgent first: by priority, then by Due date, then by
    /// name.
    fn due_on(&self, day: Date) -> Vec<AssignedTask> {
        let mut tasks: Vec<AssignedTask> = self
            .tasks
            .iter()
            .filter(|task| due_day(task) == Some(day))
            .cloned()
            .collect();
        tasks.sort_by_cached_key(|task| {
            (
                priority_rank(task.priority),
                task.due_date,
                task.name.to_lowercase(),
            )
        });
        tasks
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

/// The seven days after `today`, from the first.
fn upcoming_days(today: Date) -> impl Iterator<Item = Date> {
    std::iter::successors(today.tomorrow().ok(), |day| day.tomorrow().ok()).take(UPCOMING_DAYS)
}

impl TodayTask {
    /// `task`, due today, with when on the day: its time when its Due date has one.
    fn of(task: AssignedTask) -> Self {
        let time = task
            .due_date
            .filter(|_| task.due_date_has_time)
            .and_then(|due| ZonedDateTime::try_from(due).ok())
            .map(|due| clock_label(due.time()));
        Self {
            due_label: time.map_or_else(|| "Today".into(), Into::into),
            task,
        }
    }
}

impl UpcomingDay {
    /// `day` with the `tasks` due on it.
    fn of(day: Date, tasks: Vec<AssignedTask>) -> Self {
        Self {
            day,
            weekday: day.strftime("%a").to_string().into(),
            day_number: day.day().to_string().into(),
            tasks,
        }
    }
}

/// The local day `task` is due on; none for a Task due on no date.
fn due_day(task: &AssignedTask) -> Option<Date> {
    local_date(task.due_date?)
}

/// Where a Task of `priority` comes among those due on a day: urgent first, no priority last.
fn priority_rank(priority: Option<Priority>) -> u8 {
    match priority {
        Some(Priority::Urgent) => 0,
        Some(Priority::High) => 1,
        Some(Priority::Normal) => 2,
        Some(Priority::Low) => 3,
        None => 4,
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

    fn today_ids(buckets: &Buckets) -> Vec<&str> {
        buckets
            .today
            .iter()
            .map(|today| today.task.id.as_str())
            .collect()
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
    fn a_task_due_at_the_start_or_the_end_of_today_is_due_today() {
        let buckets = buckets_of(vec![
            due(task("start"), at(TODAY, 0, 0)),
            due(task("end"), at(TODAY, 23, 59)),
        ]);

        assert_eq!(today_ids(&buckets), ["start", "end"]);
    }

    fn with_priority(mut task: AssignedTask, priority: Option<Priority>) -> AssignedTask {
        task.priority = priority;
        task
    }

    fn named(mut task: AssignedTask, name: &str) -> AssignedTask {
        name.clone_into(&mut task.name);
        task
    }

    #[test]
    fn the_tasks_due_today_come_by_priority_then_due_time_then_name() {
        let nine = at(TODAY, 9, 0);
        let buckets = buckets_of(vec![
            due(with_priority(task("none"), None), at(TODAY, 8, 0)),
            due(with_priority(task("low"), Some(Priority::Low)), nine),
            due(
                named(
                    with_priority(task("normal b"), Some(Priority::Normal)),
                    "Beta",
                ),
                nine,
            ),
            due(
                named(
                    with_priority(task("normal a"), Some(Priority::Normal)),
                    "Alpha",
                ),
                nine,
            ),
            due(
                with_priority(task("normal early"), Some(Priority::Normal)),
                at(TODAY, 7, 0),
            ),
            due(
                with_priority(task("high"), Some(Priority::High)),
                at(TODAY, 18, 0),
            ),
            due(
                with_priority(task("urgent"), Some(Priority::Urgent)),
                at(TODAY, 20, 0),
            ),
        ]);

        assert_eq!(
            today_ids(&buckets),
            [
                "urgent",
                "high",
                "normal early",
                "normal a",
                "normal b",
                "low",
                "none"
            ]
        );
    }

    #[test]
    fn a_task_due_today_at_a_time_shows_the_time() {
        let mut timed = due(task("a"), at(TODAY, 14, 30));
        timed.due_date_has_time = true;

        let buckets = buckets_of(vec![timed]);

        assert_eq!(buckets.today[0].due_label.as_ref(), "2:30 PM");
    }

    #[test]
    fn a_task_due_today_with_no_time_says_today() {
        let buckets = buckets_of(vec![due(task("a"), at(TODAY, 0, 0))]);

        assert_eq!(buckets.today[0].due_label.as_ref(), "Today");
    }

    #[test]
    fn tasks_with_a_date_but_no_time_still_come_by_their_due_date() {
        let mut timed = due(task("timed"), at(TODAY, 10, 0));
        timed.due_date_has_time = true;
        let untimed = due(task("untimed"), at(TODAY, 4, 0));

        let buckets = buckets_of(vec![timed, untimed]);

        assert_eq!(today_ids(&buckets), ["untimed", "timed"]);
    }

    /// The ids of the Tasks of each upcoming day, from the first.
    fn upcoming_ids(buckets: &Buckets) -> Vec<Vec<&str>> {
        buckets
            .upcoming
            .iter()
            .map(|day| day.tasks.iter().map(|task| task.id.as_str()).collect())
            .collect()
    }

    fn day(day: i8) -> Date {
        date(2026, 12, day)
    }

    #[test]
    fn upcoming_holds_the_seven_days_after_today() {
        let buckets = buckets_of(Vec::new());

        let days: Vec<Date> = buckets.upcoming.iter().map(|day| day.day).collect();
        assert_eq!(days, (11..=17).map(day).collect::<Vec<_>>());
    }

    #[test]
    fn an_upcoming_day_is_named_by_its_weekday_and_its_day_of_the_month() {
        let buckets = buckets_of(Vec::new());

        let first = &buckets.upcoming[0];
        assert_eq!(
            (first.weekday.as_ref(), first.day_number.as_ref()),
            ("Fri", "11")
        );
    }

    #[test]
    fn the_end_of_today_is_today_and_the_start_of_day_one_is_upcoming() {
        let buckets = buckets_of(vec![
            due(task("today"), at(TODAY, 23, 59)),
            due(task("day one"), at(day(11), 0, 0)),
        ]);

        assert_eq!(today_ids(&buckets), ["today"]);
        assert_eq!(upcoming_ids(&buckets)[0], ["day one"]);
    }

    #[test]
    fn the_end_of_day_seven_is_upcoming() {
        let buckets = buckets_of(vec![due(task("day seven"), at(day(17), 23, 59))]);

        assert_eq!(upcoming_ids(&buckets)[6], ["day seven"]);
    }

    #[test]
    fn a_task_due_on_day_eight_or_later_is_in_neither_today_nor_upcoming() {
        let buckets = buckets_of(vec![
            due(task("day eight"), at(day(18), 0, 0)),
            due(task("later"), at(date(2027, 1, 20), 9, 0)),
        ]);

        assert_eq!(today_ids(&buckets), Vec::<&str>::new());
        assert_eq!(buckets.upcoming_count(), 0);
    }

    #[test]
    fn each_upcoming_day_comes_by_priority_then_due_time_then_name() {
        let buckets = buckets_of(vec![
            due(
                with_priority(task("low"), Some(Priority::Low)),
                at(day(13), 8, 0),
            ),
            due(named(task("none b"), "Beta"), at(day(13), 9, 0)),
            due(named(task("none a"), "Alpha"), at(day(13), 9, 0)),
            due(
                with_priority(task("urgent"), Some(Priority::Urgent)),
                at(day(13), 20, 0),
            ),
        ]);

        assert_eq!(
            upcoming_ids(&buckets)[2],
            ["urgent", "low", "none a", "none b"]
        );
    }

    #[test]
    fn upcoming_counts_the_tasks_of_its_seven_days() {
        let buckets = buckets_of(vec![
            due(task("a"), at(day(11), 9, 0)),
            due(task("b"), at(day(11), 10, 0)),
            due(task("c"), at(day(16), 9, 0)),
            due(task("today"), at(TODAY, 9, 0)),
        ]);

        assert_eq!(buckets.upcoming_count(), 3);
    }

    #[test]
    fn the_same_tasks_move_into_their_new_buckets_on_the_next_day() {
        let tasks = HomeTasks::from_pages([page(
            vec![
                due(task("today"), at(TODAY, 9, 0)),
                due(task("tomorrow"), at(day(11), 9, 0)),
                due(task("day eight"), at(day(18), 9, 0)),
            ],
            true,
        )]);

        let next_day = tasks.buckets(day(11));

        assert_eq!(overdue_ids(&next_day), ["today"]);
        assert_eq!(today_ids(&next_day), ["tomorrow"]);
        assert_eq!(upcoming_ids(&next_day)[6], ["day eight"]);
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
