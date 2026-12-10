//! The Tasks of a board grouped by Status, in the order the columns show them.

use clickup::{BoardContent, Status, Task};

/// The Tasks at one Status, as one column shows them.
pub struct TasksAtStatus<'a> {
    pub status: &'a Status,
    pub tasks: Vec<&'a Task>,
}

/// One entry per Status of the board, in its order, each with the Tasks at it in board order.
/// A Status no Task is at keeps its entry, so that its column shows.
pub fn tasks_by_status(content: &BoardContent) -> Vec<TasksAtStatus<'_>> {
    content
        .statuses
        .iter()
        .map(|status| TasksAtStatus {
            status,
            tasks: content
                .tasks
                .iter()
                .filter(|task| task.status == status.name)
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use clickup::{StatusKind, SubtaskProgress};

    use super::*;

    fn status(name: &str) -> Status {
        Status {
            name: name.to_owned(),
            color: None,
            kind: StatusKind::Custom,
        }
    }

    fn task(id: &str, status: &str, order_index: f64) -> Task {
        Task {
            id: id.to_owned(),
            custom_id: None,
            name: format!("Task {id}"),
            status: status.to_owned(),
            order_index,
            priority: None,
            due_date: None,
            assignees: Vec::new(),
            tags: Vec::new(),
            subtasks: SubtaskProgress::default(),
            description: None,
        }
    }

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
