//! The rows of the List view: one per Status of the board, in its order, each over the rows of
//! its Tasks from the most to the least urgent, in board order within a priority, as far as the
//! toolbar filters them and the groups are open.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use clickup::{BoardContent, Priority, Status, Task};
use jiff::civil::Date;

use crate::features::board::due_date::{DueTone, task_due_tone};

/// What the toolbar keeps of the Tasks.
pub struct RowFilter<'a> {
    /// What the name of a Task must hold, lowercase; empty for every Task.
    pub query: &'a str,
    /// Whether only the Tasks past their due date are kept.
    pub overdue_only: bool,
    pub today: Date,
}

impl RowFilter<'_> {
    /// Whether the filter leaves out any Task.
    pub fn is_active(&self) -> bool {
        !self.query.is_empty() || self.overdue_only
    }

    /// Whether `task`, at a Status that is `done` or not, is kept.
    fn admits(&self, task: &Task, done: bool) -> bool {
        let named = self.query.is_empty() || task.name.to_lowercase().contains(self.query);
        named && (!self.overdue_only || is_overdue(task, done, self.today))
    }
}

/// Whether `task`, at a Status that is `done` or not, is past its due date on `today`.
pub fn is_overdue(task: &Task, done: bool, today: Date) -> bool {
    task_due_tone(task, done, today) == Some(DueTone::Overdue)
}

/// How many Tasks of the board `content` are past their due date on `today`.
pub fn overdue_count(content: &BoardContent, today: Date) -> usize {
    content
        .tasks
        .iter()
        .filter(|task| {
            let done = content.status_of(task).is_some_and(Status::is_done);
            is_overdue(task, done, today)
        })
        .count()
}

/// Where a Task of `priority` stands in its group: the most urgent first, a Task of no
/// priority last.
fn priority_rank(priority: Option<Priority>) -> u8 {
    match priority {
        Some(Priority::Urgent) => 0,
        Some(Priority::High) => 1,
        Some(Priority::Normal) => 2,
        Some(Priority::Low) => 3,
        None => 4,
    }
}

/// The Tasks of each group of the board `content` that `filter` keeps, by the index of its Status:
/// those its box checks, whether the group is open or closed.
pub fn group_tasks(content: &BoardContent, filter: &RowFilter) -> Vec<Rc<[Arc<str>]>> {
    content
        .statuses
        .iter()
        .map(|status| {
            let done = status.is_done();
            content
                .tasks
                .iter()
                .filter(|task| task.status == status.name && filter.admits(task, done))
                .map(|task| Arc::from(task.id.as_str()))
                .collect()
        })
        .collect()
}

/// One row of the List view.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// The header of the group of the Status `status_index` of the board, with how many of its
    /// Tasks the filter keeps.
    Group { status_index: usize, count: usize },
    /// The Task `task_id`, at `place` among the Tasks of the board, in the group of the Status
    /// `status_index`.
    Task {
        task_id: Arc<str>,
        place: usize,
        status_index: usize,
    },
    /// The field for a new Task, at the end of the group of the Status `status_index`.
    Draft { status_index: usize },
    /// The room left under the last row, so that it scrolls clear of the dock.
    End,
}

impl Row {
    /// Whether the two rows show the same thing, which keeps the height measured for it.
    fn same_row(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Group {
                    status_index: a, ..
                },
                Self::Group {
                    status_index: b, ..
                },
            ) => a == b,
            (Self::Task { task_id: a, .. }, Self::Task { task_id: b, .. }) => a == b,
            (Self::Draft { status_index: a }, Self::Draft { status_index: b }) => a == b,
            (Self::End, Self::End) => true,
            _ => false,
        }
    }
}

/// The rows of the board `content`, as `filter` keeps its Tasks, each group sorted by
/// priority, then in board order. A group whose Status
/// `shows_tasks` says no shows its header alone. While the filter is active, a group it keeps
/// no Task of is left out.
pub fn list_rows(
    content: &BoardContent,
    filter: &RowFilter,
    shows_tasks: impl Fn(&Status) -> bool,
) -> Vec<Row> {
    let mut rows = Vec::with_capacity(content.statuses.len() + content.tasks.len() + 1);
    for (status_index, status) in content.statuses.iter().enumerate() {
        let done = status.is_done();
        let mut tasks: Vec<(usize, &Task)> = content
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| task.status == status.name && filter.admits(task, done))
            .collect();
        // Stable, so Tasks of the same priority keep their board order.
        tasks.sort_by_key(|(_, task)| priority_rank(task.priority));
        if filter.is_active() && tasks.is_empty() {
            continue;
        }
        rows.push(Row::Group {
            status_index,
            count: tasks.len(),
        });
        if shows_tasks(status) {
            rows.extend(tasks.into_iter().map(|(place, task)| Row::Task {
                task_id: task.id.as_str().into(),
                place,
                status_index,
            }));
        }
    }
    rows.push(Row::End);
    rows
}

/// Puts the field for a new Task at the end of the group of the Status `status_index` among
/// `rows`, after its header and the rows of its Tasks it shows, and returns where it lies; none
/// when `rows` leave that group out.
pub fn insert_draft(rows: &mut Vec<Row>, status_index: usize) -> Option<usize> {
    let tasks = task_rows_of(rows, status_index);
    let has_group = rows
        .iter()
        .any(|row| matches!(row, Row::Group { status_index: index, .. } if *index == status_index));
    if !has_group {
        return None;
    }
    rows.insert(tasks.end, Row::Draft { status_index });
    Some(tasks.end)
}

/// Where the rows of the Tasks of the group of the Status `status_index` lie among `rows`;
/// an empty range at its header when it shows none.
pub fn task_rows_of(rows: &[Row], status_index: usize) -> Range<usize> {
    let in_group =
        |row: &Row| matches!(row, Row::Task { status_index: index, .. } if *index == status_index);
    let start = rows
        .iter()
        .position(
            |row| matches!(row, Row::Group { status_index: index, .. } if *index == status_index),
        )
        .map_or(0, |header| header + 1);
    let count = rows[start.min(rows.len())..]
        .iter()
        .take_while(|row| in_group(row))
        .count();
    start..start + count
}

/// What changed from the rows `old` to the rows `new`: the range of `old` that gave way, and
/// how many rows came in its place. None when the rows are the same.
pub fn changed_rows(old: &[Row], new: &[Row]) -> Option<(Range<usize>, usize)> {
    let same = |(old, new): &(&Row, &Row)| old.same_row(new);
    let before = old.iter().zip(new).take_while(same).count();
    if before == old.len() && before == new.len() {
        return None;
    }
    let after = old[before..]
        .iter()
        .rev()
        .zip(new[before..].iter().rev())
        .take_while(same)
        .count();
    Some((before..old.len() - after, new.len() - before - after))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use clickup::{Priority, StatusKind};
    use jiff::civil::date;

    use super::*;
    use crate::features::board::due_date::today;
    use crate::features::board::fixtures::{status_of_kind as status, task};

    const TODAY: Date = date(2026, 12, 17);

    fn board(tasks: Vec<Task>) -> BoardContent {
        BoardContent {
            statuses: vec![
                status("to do", StatusKind::Open),
                status("doing", StatusKind::Custom),
                status("done", StatusKind::Done),
            ],
            tasks,
        }
    }

    fn named(id: &str, status: &str, name: &str) -> Task {
        Task {
            name: name.to_owned(),
            ..task(id, status, 0.)
        }
    }

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    /// The Task `id` at `status`, due `days_ago` days before now.
    fn due(id: &str, status: &str, days_ago: u32) -> Task {
        Task {
            due_date: Some(SystemTime::now() - DAY * days_ago),
            ..task(id, status, 0.)
        }
    }

    const EVERY_TASK: RowFilter<'static> = RowFilter {
        query: "",
        overdue_only: false,
        today: TODAY,
    };

    /// The rows as short words: `#n` for the header of the Status `n` with its count, the id
    /// of a Task, `end` for the room under them.
    fn words(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Group {
                    status_index,
                    count,
                } => format!("#{status_index}:{count}"),
                Row::Task { task_id, .. } => task_id.to_string(),
                Row::Draft { status_index } => format!("+{status_index}"),
                Row::End => "end".to_owned(),
            })
            .collect()
    }

    #[test]
    fn groups_the_tasks_under_their_status_in_board_order() {
        let content = board(vec![
            task("a", "doing", 0.),
            task("b", "to do", 1.),
            task("c", "doing", 2.),
        ]);

        let rows = list_rows(&content, &EVERY_TASK, |_| true);

        assert_eq!(words(&rows), ["#0:1", "b", "#1:2", "a", "c", "#2:0", "end"]);
    }

    /// The Task `id` at `status`, of `priority`.
    fn flagged(id: &str, status: &str, priority: Option<Priority>) -> Task {
        Task {
            priority,
            ..task(id, status, 0.)
        }
    }

    #[test]
    fn sorts_the_tasks_of_a_group_by_priority_then_board_order() {
        let content = board(vec![
            flagged("none", "to do", None),
            flagged("low", "to do", Some(Priority::Low)),
            flagged("high", "to do", Some(Priority::High)),
            flagged("normal", "to do", Some(Priority::Normal)),
            flagged("urgent", "to do", Some(Priority::Urgent)),
            flagged("high-2", "to do", Some(Priority::High)),
        ]);

        let rows = list_rows(&content, &EVERY_TASK, |_| true);

        assert_eq!(
            words(&rows),
            [
                "#0:6", "urgent", "high", "high-2", "normal", "low", "none", "#1:0", "#2:0", "end"
            ]
        );
    }

    #[test]
    fn a_closed_group_shows_its_header_and_count_alone() {
        let content = board(vec![task("a", "done", 0.), task("b", "to do", 1.)]);

        let rows = list_rows(&content, &EVERY_TASK, |status| !status.is_done());

        assert_eq!(words(&rows), ["#0:1", "b", "#1:0", "#2:1", "end"]);
    }

    #[test]
    fn a_search_keeps_the_tasks_whose_name_holds_it_whatever_the_case() {
        let content = board(vec![
            named("a", "to do", "Calendar week grid"),
            named("b", "doing", "Offline sync"),
            named("c", "done", "Week numbers"),
        ]);
        let filter = RowFilter {
            query: "week",
            ..EVERY_TASK
        };

        let rows = list_rows(&content, &filter, |_| true);

        assert_eq!(words(&rows), ["#0:1", "a", "#2:1", "c", "end"]);
    }

    #[test]
    fn the_overdue_filter_keeps_the_tasks_past_their_date_that_are_not_done() {
        let content = board(vec![
            due("late", "doing", 3),
            due("today", "doing", 0),
            due("done-late", "done", 14),
            task("undated", "to do", 0.),
        ]);
        let filter = RowFilter {
            overdue_only: true,
            today: today(),
            ..EVERY_TASK
        };

        let rows = list_rows(&content, &filter, |_| true);

        assert_eq!(words(&rows), ["#1:1", "late", "end"]);
    }

    #[test]
    fn the_field_for_a_new_task_ends_its_group() {
        let content = board(vec![task("a", "to do", 0.), task("b", "doing", 1.)]);
        let mut rows = list_rows(&content, &EVERY_TASK, |_| true);

        let at = insert_draft(&mut rows, 0);

        assert_eq!(at, Some(2));
        assert_eq!(
            words(&rows),
            ["#0:1", "a", "+0", "#1:1", "b", "#2:0", "end"]
        );
    }

    #[test]
    fn the_field_for_a_new_task_follows_the_header_of_a_closed_group() {
        let content = board(vec![task("a", "done", 0.)]);
        let mut rows = list_rows(&content, &EVERY_TASK, |status| !status.is_done());

        insert_draft(&mut rows, 2);

        assert_eq!(words(&rows), ["#0:0", "#1:0", "#2:1", "+2", "end"]);
    }

    #[test]
    fn the_field_for_a_new_task_stays_out_of_a_group_the_search_leaves_out() {
        let content = board(vec![named("a", "to do", "Calendar")]);
        let filter = RowFilter {
            query: "week",
            ..EVERY_TASK
        };
        let mut rows = list_rows(&content, &filter, |_| true);

        let at = insert_draft(&mut rows, 0);

        assert_eq!((at, words(&rows)), (None, vec!["end".to_owned()]));
    }

    #[test]
    fn the_tasks_of_a_group_are_those_the_search_keeps_even_while_it_is_closed() {
        let content = board(vec![
            named("a", "to do", "Calendar week grid"),
            named("b", "to do", "Offline sync"),
            named("c", "done", "Week numbers"),
        ]);
        let filter = RowFilter {
            query: "week",
            ..EVERY_TASK
        };

        let groups = group_tasks(&content, &filter);

        let ids: Vec<Vec<&str>> = groups
            .iter()
            .map(|tasks| tasks.iter().map(|id| &**id).collect())
            .collect();
        assert_eq!(ids, [vec!["a"], vec![], vec!["c"]]);
    }

    #[test]
    fn finds_the_rows_of_a_group() {
        let content = board(vec![task("a", "doing", 0.), task("b", "doing", 1.)]);
        let rows = list_rows(&content, &EVERY_TASK, |_| true);

        assert_eq!(task_rows_of(&rows, 1), 2..4);
    }

    #[test]
    fn a_closed_group_has_no_rows_after_its_header() {
        let rows = list_rows(&board(Vec::new()), &EVERY_TASK, |_| false);

        assert_eq!(task_rows_of(&rows, 1), 2..2);
    }

    #[test]
    fn opening_a_group_only_adds_its_rows() {
        let content = board(vec![task("a", "to do", 0.), task("b", "done", 1.)]);
        let closed = list_rows(&content, &EVERY_TASK, |status| !status.is_done());
        let open = list_rows(&content, &EVERY_TASK, |_| true);

        assert_eq!(changed_rows(&closed, &open), Some((4..4, 1)));
    }

    #[test]
    fn the_same_rows_change_nothing() {
        let content = board(vec![task("a", "to do", 0.)]);
        let rows = list_rows(&content, &EVERY_TASK, |_| true);

        assert_eq!(changed_rows(&rows, &rows.clone()), None);
    }
}
