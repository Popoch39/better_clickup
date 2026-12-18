//! The rows of the List view: one per Status of the board, in its order, each over the rows of
//! its Tasks from the most to the least urgent, in board order within a priority, as far as the
//! toolbar filters them and the groups are open.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use clickup::{BoardContent, Priority, Status, Task};

use crate::features::board::filter::TaskFilter;
use crate::features::board::task_count::TaskCount;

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
pub fn group_tasks(content: &BoardContent, filter: &TaskFilter) -> Vec<Rc<[Arc<str>]>> {
    content
        .statuses
        .iter()
        .map(|status| {
            let done = status.is_done();
            content
                .tasks
                .iter()
                .filter(|task| task.status == status.name && filter.keeps(task, done))
                .map(|task| Arc::from(task.id.as_str()))
                .collect()
        })
        .collect()
}

/// One row of the List view.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// The header of the group of the Status `status_index` of the board, with how many of its
    /// Tasks the filter keeps, out of all.
    Group {
        status_index: usize,
        count: TaskCount,
    },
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
/// priority, then in board order. The rows of the Tasks it just left out that are still
/// `leaving` stay at their place, uncounted. A group shows the rows of its Tasks that
/// `shown_rows` gives for its Status, by their place in it, under its header. While the filter is active, a group it keeps no Task of is left out once
/// its rows have left.
pub fn list_rows(
    content: &BoardContent,
    filter: &TaskFilter,
    shown_rows: impl Fn(&Status) -> Range<usize>,
    leaving: impl Fn(&str) -> bool,
) -> Vec<Row> {
    let mut rows = Vec::with_capacity(content.statuses.len() + content.tasks.len() + 1);
    for (status_index, status) in content.statuses.iter().enumerate() {
        let done = status.is_done();
        let at_status = content
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| task.status == status.name);
        let mut total = 0;
        let mut kept = 0;
        let mut tasks: Vec<(usize, &Task)> = at_status
            .filter(|(_, task)| {
                total += 1;
                let keeps = filter.keeps(task, done);
                kept += usize::from(keeps);
                keeps || leaving(&task.id)
            })
            .collect();
        // Stable, so Tasks of the same priority keep their board order.
        tasks.sort_by_key(|(_, task)| priority_rank(task.priority));
        if filter.is_active() && tasks.is_empty() {
            continue;
        }
        rows.push(Row::Group {
            status_index,
            count: TaskCount::new(kept, total),
        });
        let shown = shown_rows(status);
        let shown_tasks = tasks.into_iter().skip(shown.start).take(shown.len());
        rows.extend(shown_tasks.map(|(place, task)| Row::Task {
            task_id: task.id.as_str().into(),
            place,
            status_index,
        }));
    }
    rows.push(Row::End);
    rows
}

/// Where the header of each group lies among `rows`, in their order.
pub fn group_starts(rows: &[Row]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter_map(|(index, row)| matches!(row, Row::Group { .. }).then_some(index))
        .collect()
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

    use super::*;
    use crate::features::board::due_date::today;
    use crate::features::board::fixtures::{status_of_kind as status, task};
    use crate::features::board::list_view::folds::ALL_ROWS;
    use crate::session::Filter;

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

    /// The Filter whose search holds `search`.
    fn searching(search: &str) -> Filter {
        let mut filter = Filter::default();
        filter.set_search(search);
        filter
    }

    /// The rows of the board `content` as `filter` keeps its Tasks today.
    fn rows_kept(
        content: &BoardContent,
        filter: &Filter,
        shows_tasks: impl Fn(&Status) -> bool,
    ) -> Vec<Row> {
        list_rows(
            content,
            &TaskFilter::new(filter, "183", today()),
            |status| if shows_tasks(status) { ALL_ROWS } else { 0..0 },
            |_| false,
        )
    }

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

        let rows = rows_kept(&content, &Filter::default(), |_| true);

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

        let rows = rows_kept(&content, &Filter::default(), |_| true);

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

        let rows = rows_kept(&content, &Filter::default(), |status| !status.is_done());

        assert_eq!(words(&rows), ["#0:1", "b", "#1:0", "#2:1", "end"]);
    }

    #[test]
    fn a_search_keeps_the_tasks_whose_name_holds_it_whatever_the_case() {
        let content = board(vec![
            named("a", "to do", "Calendar week grid"),
            named("b", "doing", "Offline sync"),
            named("c", "done", "Week numbers"),
        ]);
        let filter = searching("week");

        let rows = rows_kept(&content, &filter, |_| true);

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
        let mut filter = Filter::default();
        filter.toggle_overdue();

        let rows = rows_kept(&content, &filter, |_| true);

        // The group of "doing" holds "today" too, which the filter hides: it counts 1 of 2.
        assert_eq!(words(&rows), ["#1:1/2", "late", "end"]);
    }

    #[test]
    fn the_row_of_a_task_the_search_just_left_out_stays_at_its_place_uncounted_while_it_leaves() {
        let content = board(vec![
            named("a", "to do", "Calendar week grid"),
            named("b", "to do", "Offline sync"),
            named("c", "doing", "Release notes"),
        ]);
        let filter = searching("week");

        let rows = list_rows(
            &content,
            &TaskFilter::new(&filter, "183", today()),
            |_| ALL_ROWS,
            |task_id| task_id != "a",
        );

        assert_eq!(words(&rows), ["#0:1/2", "a", "b", "#1:0/1", "c", "end"]);
    }

    #[test]
    fn the_field_for_a_new_task_ends_its_group() {
        let content = board(vec![task("a", "to do", 0.), task("b", "doing", 1.)]);
        let mut rows = rows_kept(&content, &Filter::default(), |_| true);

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
        let mut rows = rows_kept(&content, &Filter::default(), |status| !status.is_done());

        insert_draft(&mut rows, 2);

        assert_eq!(words(&rows), ["#0:0", "#1:0", "#2:1", "+2", "end"]);
    }

    #[test]
    fn the_field_for_a_new_task_stays_out_of_a_group_the_search_leaves_out() {
        let content = board(vec![named("a", "to do", "Calendar")]);
        let filter = searching("week");
        let mut rows = rows_kept(&content, &filter, |_| true);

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
        let filter = searching("week");

        let groups = group_tasks(&content, &TaskFilter::new(&filter, "183", today()));

        let ids: Vec<Vec<&str>> = groups
            .iter()
            .map(|tasks| tasks.iter().map(|id| &**id).collect())
            .collect();
        assert_eq!(ids, [vec!["a"], vec![], vec!["c"]]);
    }

    #[test]
    fn finds_the_rows_of_a_group() {
        let content = board(vec![task("a", "doing", 0.), task("b", "doing", 1.)]);
        let rows = rows_kept(&content, &Filter::default(), |_| true);

        assert_eq!(task_rows_of(&rows, 1), 2..4);
    }

    #[test]
    fn a_closed_group_has_no_rows_after_its_header() {
        let rows = rows_kept(&board(Vec::new()), &Filter::default(), |_| false);

        assert_eq!(task_rows_of(&rows, 1), 2..2);
    }

    #[test]
    fn opening_a_group_only_adds_its_rows() {
        let content = board(vec![task("a", "to do", 0.), task("b", "done", 1.)]);
        let closed = rows_kept(&content, &Filter::default(), |status| !status.is_done());
        let open = rows_kept(&content, &Filter::default(), |_| true);

        assert_eq!(changed_rows(&closed, &open), Some((4..4, 1)));
    }

    #[test]
    fn the_same_rows_change_nothing() {
        let content = board(vec![task("a", "to do", 0.)]);
        let rows = rows_kept(&content, &Filter::default(), |_| true);

        assert_eq!(changed_rows(&rows, &rows.clone()), None);
    }

    #[test]
    fn the_headers_of_the_groups_are_found_where_they_lie_among_the_rows() {
        let content = board(vec![
            task("a", "to do", 0.),
            task("b", "to do", 1.),
            task("c", "done", 2.),
        ]);

        let rows = rows_kept(&content, &Filter::default(), |_| true);

        assert_eq!(group_starts(&rows), [0, 3, 4]);
    }
}
