//! The Tasks of a board in the order the columns show them, left to right and top to bottom:
//! where a Task stands among them, and which one comes before or after it. The Task sheet steps
//! through them.

use clickup::BoardContent;

use crate::features::board::columns::tasks_at;

/// Where a Task stands among the Tasks of its board: the `number`th of `count`, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskPlace {
    pub number: usize,
    pub count: usize,
}

/// Which way to step from a Task to the next one shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
}

/// The ids of the Tasks of `content` in the order the columns show them. A Task at a Status
/// the board has no column for is not shown, so not counted.
fn shown_order(content: &BoardContent) -> Vec<&str> {
    content
        .statuses
        .iter()
        .flat_map(|status| tasks_at(content, status))
        .map(|task| task.id.as_str())
        .collect()
}

/// Where the Task `task_id` stands on the board; nowhere when the board does not show it.
pub fn place_of(content: &BoardContent, task_id: &str) -> Option<TaskPlace> {
    let order = shown_order(content);
    let index = order.iter().position(|id| *id == task_id)?;
    Some(TaskPlace {
        number: index + 1,
        count: order.len(),
    })
}

/// The Task one `step` from the Task `task_id`, going round from the last to the first and
/// back; none when the board does not show that Task.
pub fn step_from<'a>(content: &'a BoardContent, task_id: &str, step: Step) -> Option<&'a str> {
    let order = shown_order(content);
    let index = order.iter().position(|id| *id == task_id)?;
    let count = order.len();
    let next = match step {
        Step::Previous => (index + count - 1) % count,
        Step::Next => (index + 1) % count,
    };
    Some(order[next])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::{status, task};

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

    #[test]
    fn a_task_is_counted_in_the_order_of_the_columns() {
        let expected = TaskPlace {
            number: 3,
            count: 4,
        };
        assert_eq!(place_of(&content(), "a"), Some(expected));
    }

    #[test]
    fn a_task_the_board_does_not_show_has_no_place() {
        assert_eq!(place_of(&content(), "gone"), None);
    }

    #[test]
    fn the_next_task_is_the_one_below_or_at_the_top_of_the_next_column() {
        assert_eq!(step_from(&content(), "e", Step::Next), Some("a"));
    }

    #[test]
    fn the_next_task_after_the_last_is_the_first() {
        assert_eq!(step_from(&content(), "c", Step::Next), Some("b"));
    }

    #[test]
    fn the_previous_task_before_the_first_is_the_last() {
        assert_eq!(step_from(&content(), "b", Step::Previous), Some("c"));
    }

    #[test]
    fn a_task_at_a_status_without_a_column_is_skipped() {
        let mut content = content();
        content.tasks.push(task("x", "archived", 4.));

        assert_eq!(step_from(&content, "c", Step::Previous), Some("a"));
    }
}
