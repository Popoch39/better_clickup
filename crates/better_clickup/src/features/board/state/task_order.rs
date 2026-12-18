//! The Tasks of a board in the order the columns show them, left to right and top to bottom:
//! where a Task stands among those the Filter keeps, and which kept one comes before or after it.
//! The Task sheet steps through them.

use clickup::BoardContent;

use crate::features::board::columns::tasks_at;
use crate::features::board::filter::TaskFilter;

/// Where a Task stands among the Tasks of its board the Filter keeps: the `number`th of `count`,
/// from 1; no number for a Task the Filter hides, open as it stopped matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskPlace {
    pub number: Option<usize>,
    pub count: usize,
}

/// Which way to step from a Task to the next one shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
}

/// The ids of the Tasks of `content` in the order the columns show them, each with whether
/// `filter` keeps it. A Task at a Status the board has no column for is not shown, so not
/// counted.
fn shown_order<'a>(content: &'a BoardContent, filter: &TaskFilter) -> Vec<(&'a str, bool)> {
    content
        .statuses
        .iter()
        .flat_map(|status| {
            let done = status.is_done();
            tasks_at(content, status)
                .into_iter()
                .map(move |task| (task.id.as_str(), filter.keeps(task, done)))
        })
        .collect()
}

/// Where the Task `task_id` stands among the Tasks of the board `filter` keeps; nowhere when
/// the board does not show that Task.
pub fn place_of(content: &BoardContent, task_id: &str, filter: &TaskFilter) -> Option<TaskPlace> {
    let order = shown_order(content, filter);
    let index = order.iter().position(|(id, _)| *id == task_id)?;
    let kept_before = order[..index].iter().filter(|(_, kept)| *kept).count();
    Some(TaskPlace {
        number: order[index].1.then_some(kept_before + 1),
        count: order.iter().filter(|(_, kept)| *kept).count(),
    })
}

/// The Task `filter` keeps one `step` from the Task `task_id`, going round from the last to
/// the first and back. A Task the Filter hides steps to the kept one nearest to it that way.
/// None when the board does not show that Task, or the Filter keeps no Task.
pub fn step_from<'a>(
    content: &'a BoardContent,
    task_id: &str,
    step: Step,
    filter: &TaskFilter,
) -> Option<&'a str> {
    let order = shown_order(content, filter);
    let index = order.iter().position(|(id, _)| *id == task_id)?;
    let count = order.len();
    (1..=count)
        .map(|offset| match step {
            Step::Previous => order[(index + count - offset) % count],
            Step::Next => order[(index + offset) % count],
        })
        .find_map(|(id, kept)| kept.then_some(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::due_date::today;
    use crate::features::board::fixtures::{status, task};
    use crate::session::Filter;

    /// Two columns: "to do" with b and e, then "done" with a and c, in that order.
    fn content() -> BoardContent {
        BoardContent {
            statuses: vec![status("to do"), status("done")],
            tasks: vec![
                task("a", "done", 1.),
                task("b", "to do", 2.),
                task("c", "done", 3.),
                task("e", "to do", 5.),
            ],
        }
    }

    /// No Filter: every Task is kept.
    fn place(content: &BoardContent, task_id: &str) -> Option<TaskPlace> {
        place_of(
            content,
            task_id,
            &TaskFilter::new(&Filter::default(), "183", today()),
        )
    }

    fn next(content: &BoardContent, task_id: &str, step: Step) -> Option<String> {
        let filter = Filter::default();
        step_from(
            content,
            task_id,
            step,
            &TaskFilter::new(&filter, "183", today()),
        )
        .map(str::to_owned)
    }

    #[test]
    fn a_task_is_counted_in_the_order_of_the_columns() {
        let expected = TaskPlace {
            number: Some(3),
            count: 4,
        };
        assert_eq!(place(&content(), "a"), Some(expected));
    }

    #[test]
    fn a_task_the_board_does_not_show_has_no_place() {
        assert_eq!(place(&content(), "gone"), None);
    }

    #[test]
    fn the_next_task_is_the_one_below_or_at_the_top_of_the_next_column() {
        assert_eq!(next(&content(), "e", Step::Next).as_deref(), Some("a"));
    }

    #[test]
    fn the_next_task_after_the_last_is_the_first() {
        assert_eq!(next(&content(), "c", Step::Next).as_deref(), Some("b"));
    }

    #[test]
    fn the_previous_task_before_the_first_is_the_last() {
        assert_eq!(next(&content(), "b", Step::Previous).as_deref(), Some("c"));
    }

    #[test]
    fn a_task_at_a_status_without_a_column_is_skipped() {
        let mut content = content();
        content.tasks.push(task("x", "archived", 4.));

        assert_eq!(next(&content, "c", Step::Previous).as_deref(), Some("a"));
    }
}
