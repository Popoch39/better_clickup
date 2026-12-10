//! Moving a Task to another Status on the board, before ClickUp confirms it: the move shows at
//! once, then settles on the Task ClickUp answers with, or rolls back.

use clickup::{BoardContent, Task};

/// A Task moved on the board and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskMove {
    pub task_id: String,
    /// The name of the Status the Task was at.
    pub from: String,
    /// The name of the Status the Task was moved to.
    pub to: String,
}

impl TaskMove {
    /// Moves the Task `task_id` to the Status `to`. It keeps its order index, so it shows at
    /// its place among the Tasks of that Status.
    ///
    /// Nothing moves, and there is nothing to confirm, when the board has no such Task or the
    /// Task is already at `to`.
    pub fn apply(content: &mut BoardContent, task_id: &str, to: &str) -> Option<Self> {
        let task = content.tasks.iter_mut().find(|task| task.id == task_id)?;
        if task.status == to {
            return None;
        }
        let from = std::mem::replace(&mut task.status, to.to_owned());
        Some(Self {
            task_id: task_id.to_owned(),
            from,
            to: to.to_owned(),
        })
    }

    /// Puts the Task back at the Status it was at, after ClickUp refused the move. Returns
    /// whether it went back: a Task moved again since stays where that later move put it.
    pub fn roll_back(&self, content: &mut BoardContent) -> bool {
        match self.still_moved(content) {
            Some(task) => {
                task.status.clone_from(&self.from);
                true
            }
            None => false,
        }
    }

    /// Replaces the moved Task with `answered`, the Task as ClickUp holds it after the move, at
    /// the place of its order index, keeping its Subtask progress. A Task moved again since is left to that later move.
    pub fn settle(&self, content: &mut BoardContent, mut answered: Task) {
        let Some(moved) = self.still_moved(content) else {
            return;
        };
        // ClickUp answers with the Task alone: only the board, which has its Subtasks, knows how
        // far they are.
        answered.subtasks = moved.subtasks;
        content.tasks.retain(|task| task.id != self.task_id);
        // The board is in order index order; a Task at the same index as others comes after
        // them, as ClickUp lists Tasks of equal index in the order they come.
        let place = content
            .tasks
            .partition_point(|task| task.order_index <= answered.order_index);
        content.tasks.insert(place, answered);
    }

    /// The moved Task, while it is still where this move put it.
    fn still_moved<'a>(&self, content: &'a mut BoardContent) -> Option<&'a mut Task> {
        content
            .tasks
            .iter_mut()
            .find(|task| task.id == self.task_id && task.status == self.to)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{Status, StatusKind, SubtaskProgress};

    use super::*;
    use crate::features::board::columns::tasks_by_status;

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
            name: format!("Task {id}"),
            custom_id: None,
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

    /// A board of two Statuses: "a" and "c" to do, "b" and "d" in progress.
    fn board() -> BoardContent {
        BoardContent {
            statuses: vec![status("to do"), status("in progress")],
            tasks: vec![
                task("a", "to do", 1.),
                task("b", "in progress", 2.),
                task("c", "to do", 3.),
                task("d", "in progress", 4.),
            ],
        }
    }

    /// Each column as its Status name and the ids of its Tasks.
    fn columns(content: &BoardContent) -> Vec<(&str, Vec<&str>)> {
        tasks_by_status(content)
            .into_iter()
            .map(|column| {
                let ids = column.tasks.iter().map(|task| task.id.as_str()).collect();
                (column.status.name.as_str(), ids)
            })
            .collect()
    }

    #[test]
    fn shows_the_task_in_its_new_column_at_the_place_of_its_order_index() {
        let mut content = board();

        let moved = TaskMove::apply(&mut content, "c", "in progress");

        let expected_move = TaskMove {
            task_id: "c".to_owned(),
            from: "to do".to_owned(),
            to: "in progress".to_owned(),
        };
        assert_eq!(moved, Some(expected_move));
        let expected = vec![("to do", vec!["a"]), ("in progress", vec!["b", "c", "d"])];
        assert_eq!(columns(&content), expected);
    }

    #[test]
    fn leaves_a_task_dropped_on_its_own_status_where_it_is() {
        let mut content = board();

        let moved = TaskMove::apply(&mut content, "c", "to do");

        assert_eq!(moved, None);
        assert_eq!(content, board());
    }

    #[test]
    fn moves_nothing_for_a_task_the_board_does_not_have() {
        let mut content = board();

        let moved = TaskMove::apply(&mut content, "z", "in progress");

        assert_eq!(moved, None);
        assert_eq!(content, board());
    }

    #[test]
    fn rolls_the_task_back_to_its_former_column_at_its_place() {
        let mut content = board();
        let moved = TaskMove::apply(&mut content, "a", "in progress").expect("the Task moves");

        let rolled_back = moved.roll_back(&mut content);

        assert!(rolled_back);
        assert_eq!(content, board());
    }

    #[test]
    fn leaves_a_task_moved_again_since_where_the_later_move_put_it() {
        let mut content = BoardContent {
            statuses: vec![status("to do"), status("in progress"), status("done")],
            ..board()
        };
        let first = TaskMove::apply(&mut content, "a", "in progress").expect("the Task moves");
        TaskMove::apply(&mut content, "a", "done").expect("the Task moves again");

        let rolled_back = first.roll_back(&mut content);

        assert!(!rolled_back);
        let expected = vec![
            ("to do", vec!["c"]),
            ("in progress", vec!["b", "d"]),
            ("done", vec!["a"]),
        ];
        assert_eq!(columns(&content), expected);
    }

    #[test]
    fn settles_on_the_task_clickup_answers_with_at_the_place_of_its_order_index() {
        let mut content = board();
        let moved = TaskMove::apply(&mut content, "a", "in progress").expect("the Task moves");
        let answered = Task {
            name: "Renamed in ClickUp".to_owned(),
            ..task("a", "in progress", 5.)
        };

        moved.settle(&mut content, answered.clone());

        let expected = vec![("to do", vec!["c"]), ("in progress", vec!["b", "d", "a"])];
        assert_eq!(columns(&content), expected);
        assert_eq!(content.tasks.last(), Some(&answered));
    }

    #[test]
    fn does_not_settle_a_task_moved_again_since() {
        let mut content = board();
        let first = TaskMove::apply(&mut content, "a", "in progress").expect("the Task moves");
        TaskMove::apply(&mut content, "a", "to do").expect("the Task moves back");
        let before = content.clone();

        first.settle(&mut content, task("a", "in progress", 1.));

        assert_eq!(content, before);
    }

    #[test]
    fn keeps_the_subtask_progress_clickup_does_not_send_with_the_moved_task() {
        let progress = SubtaskProgress { total: 5, done: 3 };
        let mut content = board();
        content.tasks[0].subtasks = progress;
        let moved = TaskMove::apply(&mut content, "a", "in progress").expect("the Task moves");

        moved.settle(&mut content, task("a", "in progress", 1.));

        let settled = content.tasks.iter().find(|task| task.id == "a");
        assert_eq!(settled.map(|task| task.subtasks), Some(progress));
    }
}
