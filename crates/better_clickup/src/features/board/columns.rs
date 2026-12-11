//! The Tasks of a board grouped by Status, in the order the columns show them.

use clickup::{BoardContent, Status, Task};

/// The Tasks of the board at the Status `status`, in board order, as its column shows them.
pub fn tasks_at<'a>(content: &'a BoardContent, status: &Status) -> Vec<&'a Task> {
    content
        .tasks
        .iter()
        .filter(|task| task.status == status.name)
        .collect()
}

/// A card of a column: a Task at its Status, or one that has just left the board from it.
pub struct ColumnCard<'a> {
    pub task: &'a Task,
    pub leaving: bool,
}

/// The cards of the column of the Status `status`: its Tasks in board order, with the Tasks
/// `departures` that left from it at the place they had.
pub fn cards_at<'a>(
    content: &'a BoardContent,
    departures: &'a [Task],
    status: &Status,
) -> Vec<ColumnCard<'a>> {
    let mut cards: Vec<ColumnCard<'a>> = tasks_at(content, status)
        .into_iter()
        .map(|task| ColumnCard {
            task,
            leaving: false,
        })
        .collect();
    for task in departures.iter().filter(|task| task.status == status.name) {
        let place = cards.partition_point(|card| card.task.order_index <= task.order_index);
        cards.insert(
            place,
            ColumnCard {
                task,
                leaving: true,
            },
        );
    }
    cards
}

/// Puts `task` among the Tasks of the board at the place of its order index. The board is in
/// order index order; a Task at the same index as others comes after them, as ClickUp lists Tasks
/// of equal index in the order they come.
pub fn insert_in_order(content: &mut BoardContent, task: Task) {
    let place = content
        .tasks
        .partition_point(|shown| shown.order_index <= task.order_index);
    content.tasks.insert(place, task);
}

/// The Tasks at one Status, as one column shows them.
#[cfg(test)]
pub struct TasksAtStatus<'a> {
    pub status: &'a Status,
    pub tasks: Vec<&'a Task>,
}

/// One entry per Status of the board, in its order, each with the Tasks at it in board order.
/// A Status no Task is at keeps its entry, so that its column shows.
#[cfg(test)]
pub fn tasks_by_status(content: &BoardContent) -> Vec<TasksAtStatus<'_>> {
    content
        .statuses
        .iter()
        .map(|status| TasksAtStatus {
            status,
            tasks: tasks_at(content, status),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::{status, task};

    /// Each column as its Status name and the ids of its Tasks.
    fn summary(content: &BoardContent) -> Vec<(&str, Vec<&str>)> {
        tasks_by_status(content)
            .into_iter()
            .map(|column| {
                let ids = column.tasks.iter().map(|task| task.id.as_str()).collect();
                (column.status.name.as_str(), ids)
            })
            .collect()
    }

    #[test]
    fn gives_each_status_its_tasks_in_board_order() {
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress"), status("done")],
            tasks: vec![
                task("a", "done", 1.),
                task("b", "to do", 2.),
                task("c", "done", 3.),
                task("d", "in progress", 4.),
                task("e", "to do", 5.),
            ],
        };

        let expected = vec![
            ("to do", vec!["b", "e"]),
            ("in progress", vec!["d"]),
            ("done", vec!["a", "c"]),
        ];
        assert_eq!(summary(&content), expected);
    }

    #[test]
    fn puts_the_tasks_leaving_a_column_at_their_place_among_its_tasks() {
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress")],
            tasks: vec![task("a", "to do", 1.), task("c", "to do", 3.)],
        };
        let departures = [task("b", "to do", 2.), task("x", "in progress", 4.)];

        let cards: Vec<(&str, bool)> = cards_at(&content, &departures, &content.statuses[0])
            .iter()
            .map(|card| (card.task.id.as_str(), card.leaving))
            .collect();

        assert_eq!(cards, [("a", false), ("b", true), ("c", false)]);
    }

    #[test]
    fn keeps_the_statuses_no_task_is_at() {
        let content = BoardContent {
            statuses: vec![status("to do"), status("in progress"), status("done")],
            tasks: vec![task("a", "in progress", 1.)],
        };

        let expected = vec![
            ("to do", vec![]),
            ("in progress", vec!["a"]),
            ("done", vec![]),
        ];
        assert_eq!(summary(&content), expected);
    }
}
