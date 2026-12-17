//! Moving a Task to another Status on the board, before ClickUp confirms it: the move shows at
//! once, then settles on the Task ClickUp answers with, or rolls back.

use clickup::{BoardContent, Task};

use super::columns::insert_in_order;

/// What a move ClickUp refused leaves to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The name of the Task that did not move.
    pub task_name: String,
    /// Whether the Task went back to the Status it was at.
    pub rolled_back: bool,
}

/// A Task moved on the board and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskMove {
    pub task_id: String,
    /// The name of the Task when it moved, to tell which one ClickUp refused to move even once
    /// the board no longer has it.
    pub task_name: String,
    /// The name of the Status the Task was at.
    pub from: String,
    /// The name of the Status the Task was moved to.
    pub to: String,
}

impl TaskMove {
    /// Moves the Task `task_id`, top-level or a Subtask, to the Status `to`. It keeps its
    /// order index, so it shows at its place among the Tasks of that Status; a Subtask stays
    /// under its parent.
    ///
    /// Nothing moves, and there is nothing to confirm, when the board has no such Task or the
    /// Task is already at `to`.
    pub fn apply(content: &mut BoardContent, task_id: &str, to: &str) -> Option<Self> {
        let task = content.task(task_id)?;
        if task.status == to {
            return None;
        }
        let task_name = task.name.clone();
        let from = content.set_status(task_id, to)?;
        Some(Self {
            task_id: task_id.to_owned(),
            task_name,
            from,
            to: to.to_owned(),
        })
    }

    /// Puts the Task back at the Status it was at, after ClickUp refused the move. Returns
    /// whether it went back: a Task moved again since stays where that later move put it.
    pub fn roll_back(&self, content: &mut BoardContent) -> bool {
        if self.still_moved(content).is_none() {
            return false;
        }
        content.set_status(&self.task_id, &self.from).is_some()
    }

    /// Takes in that ClickUp refused the move: puts the Task back on `content`, the board as far
    /// as it is loaded, and tells what to say about it. The refusal is told even when the board
    /// is loading again and has no Task to put back.
    pub fn refuse(&self, content: Option<&mut BoardContent>) -> Refusal {
        Refusal {
            task_name: self.task_name.clone(),
            rolled_back: content.is_some_and(|content| self.roll_back(content)),
        }
    }

    /// Replaces the moved Task with `answered`, the Task as ClickUp holds it after the move,
    /// keeping its Subtask progress: a top-level Task at the place of its order index, a Subtask
    /// where it is under its parent. A Task moved again since is left to that later move.
    pub fn settle(&self, content: &mut BoardContent, mut answered: Task) {
        let top_level = content.tasks.iter().any(|task| task.id == self.task_id);
        let Some(moved) = self.still_moved(content) else {
            return;
        };
        // ClickUp answers with the Task alone: only the board, which has its Subtasks, knows how
        // far they are.
        answered.subtasks = moved.subtasks;
        answered.subtask_list = std::mem::take(&mut moved.subtask_list);
        if !top_level {
            *moved = answered;
            return;
        }
        content.tasks.retain(|task| task.id != self.task_id);
        insert_in_order(content, answered);
    }

    /// The moved Task, top-level or a Subtask, while it is still where this move put it.
    fn still_moved<'a>(&self, content: &'a mut BoardContent) -> Option<&'a mut Task> {
        content
            .task_mut(&self.task_id)
            .filter(|task| task.status == self.to)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{StatusKind, SubtaskProgress};

    use super::*;
    use crate::features::board::columns::tasks_by_status;
    use crate::features::board::fixtures::{status, status_of_kind, task, with_subtasks};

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
            task_name: "Task c".to_owned(),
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
    fn names_the_task_of_a_move_refused_while_the_board_loads_again() {
        let mut content = board();
        let moved = TaskMove::apply(&mut content, "c", "in progress").expect("the Task moves");

        // Loading again, the board has no Task to roll back when ClickUp refuses the move.
        let refusal = moved.refuse(None);

        let expected = Refusal {
            task_name: "Task c".to_owned(),
            rolled_back: false,
        };
        assert_eq!(refusal, expected);
    }

    #[test]
    fn rolls_back_and_names_the_task_of_a_refused_move() {
        let mut content = board();
        let moved = TaskMove::apply(&mut content, "c", "in progress").expect("the Task moves");

        let refusal = moved.refuse(Some(&mut content));

        let expected = Refusal {
            task_name: "Task c".to_owned(),
            rolled_back: true,
        };
        assert_eq!(refusal, expected);
        assert_eq!(content, board());
    }

    /// The board, with "a" the parent of the Subtask "s", to do, and a done Status.
    fn board_with_subtask() -> BoardContent {
        let mut content = board();
        content
            .statuses
            .push(status_of_kind("done", StatusKind::Closed));
        content.tasks[0] = with_subtasks(task("a", "to do", 1.), &[("s", status("to do"))]);
        content
    }

    #[test]
    fn moves_a_subtask_under_its_parent_and_counts_it_done() {
        let mut content = board_with_subtask();

        TaskMove::apply(&mut content, "s", "done").expect("the Subtask moves");

        let parent = &content.tasks[0];
        assert_eq!(
            (
                parent.subtask_list[0].task.status.as_str(),
                parent.subtask_list[0].status.name.as_str(),
                parent.subtasks.done,
            ),
            ("done", "done", 1)
        );
    }

    #[test]
    fn leaves_the_columns_as_they_are_when_a_subtask_moves() {
        let mut content = board_with_subtask();

        TaskMove::apply(&mut content, "s", "in progress").expect("the Subtask moves");

        assert_eq!(columns(&content), columns(&board_with_subtask()));
    }

    #[test]
    fn rolls_a_refused_subtask_move_back() {
        let mut content = board_with_subtask();
        let moved = TaskMove::apply(&mut content, "s", "done").expect("the Subtask moves");

        let rolled_back = moved.roll_back(&mut content);

        assert!(rolled_back);
        assert_eq!(content, board_with_subtask());
    }

    #[test]
    fn settles_a_subtask_under_its_parent() {
        let mut content = board_with_subtask();
        let moved = TaskMove::apply(&mut content, "s", "done").expect("the Subtask moves");
        let answered = Task {
            name: "Renamed in ClickUp".to_owned(),
            ..task("s", "done", 7.)
        };

        moved.settle(&mut content, answered.clone());

        assert_eq!(content.tasks.len(), board_with_subtask().tasks.len());
        assert_eq!(content.tasks[0].subtask_list[0].task, answered);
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
