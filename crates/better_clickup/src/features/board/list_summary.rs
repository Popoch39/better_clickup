//! What the header says about the whole List: how many of its Tasks are done, who works in it,
//! and how many are overdue. The Filter leaves none of them out.

use std::collections::HashSet;

use clickup::{BoardContent, Status, User};

use super::due_date::today;
use super::filter::overdue_count;

/// What the header says about the whole List, worked out once each time the board changes rather
/// than on every frame the Board view draws: both read every Task of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSummary {
    pub progress: ListProgress,
    /// Everyone assigned to a Task of the List, as [`list_assignees`] gives them.
    pub assignees: Vec<User>,
    /// How many Tasks of the List are past their due date, which the Overdue toggle shows.
    pub overdue: usize,
}

impl ListSummary {
    pub fn of(content: &BoardContent) -> Self {
        Self {
            progress: list_progress(content),
            assignees: list_assignees(content).into_iter().cloned().collect(),
            overdue: overdue_count(content, today()),
        }
    }
}

/// How many top-level Tasks of the List are at a done Status, out of all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListProgress {
    pub done: usize,
    pub total: usize,
}

/// How far the List is. A Task at a Status the board does not have counts as not done.
pub fn list_progress(content: &BoardContent) -> ListProgress {
    let done = content
        .tasks
        .iter()
        .filter(|task| content.status_of(task).is_some_and(Status::is_done))
        .count();
    ListProgress {
        done,
        total: content.tasks.len(),
    }
}

/// Everyone assigned to a Task of the List, each once, in the order they first appear on the
/// board.
pub fn list_assignees(content: &BoardContent) -> Vec<&User> {
    let mut seen = HashSet::new();
    content
        .tasks
        .iter()
        .flat_map(|task| &task.assignees)
        .filter(|user| seen.insert(user.id.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use clickup::{StatusKind, Task};

    use super::*;
    use crate::features::board::fixtures::{self, user};

    fn status(name: &str, kind: StatusKind) -> Status {
        Status {
            kind,
            ..fixtures::status(name)
        }
    }

    fn task(id: &str, status: &str, assignees: Vec<User>) -> Task {
        Task {
            assignees,
            ..fixtures::task(id, status, 0.)
        }
    }

    fn board(tasks: Vec<Task>) -> BoardContent {
        BoardContent {
            statuses: vec![
                status("to do", StatusKind::Open),
                status("review", StatusKind::Custom),
                status("shipped", StatusKind::Done),
                status("closed", StatusKind::Closed),
            ],
            tasks,
        }
    }

    #[test]
    fn counts_the_tasks_at_a_done_or_closed_status_out_of_all() {
        let content = board(vec![
            task("a", "to do", Vec::new()),
            task("b", "shipped", Vec::new()),
            task("c", "review", Vec::new()),
            task("d", "closed", Vec::new()),
            task("e", "to do", Vec::new()),
        ]);

        assert_eq!(list_progress(&content), ListProgress { done: 2, total: 5 });
    }

    #[test]
    fn an_empty_list_has_nothing_done_out_of_nothing() {
        assert_eq!(
            list_progress(&board(Vec::new())),
            ListProgress { done: 0, total: 0 }
        );
    }

    #[test]
    fn a_task_at_a_status_the_board_does_not_have_is_not_done() {
        let content = board(vec![task("a", "gone", Vec::new())]);

        assert_eq!(list_progress(&content), ListProgress { done: 0, total: 1 });
    }

    #[test]
    fn lists_everyone_assigned_once_in_the_order_they_first_appear() {
        let maya = user("1", "Maya Chen");
        let theo = user("2", "Theo Martin");
        let sam = user("3", "Sam Okafor");
        let content = board(vec![
            task("a", "to do", vec![theo.clone()]),
            task("b", "to do", Vec::new()),
            task("c", "shipped", vec![maya.clone(), theo.clone()]),
            task("d", "review", vec![sam.clone(), maya.clone()]),
        ]);

        let names: Vec<&str> = list_assignees(&content)
            .iter()
            .map(|user| user.username.as_str())
            .collect();
        assert_eq!(names, ["Theo Martin", "Maya Chen", "Sam Okafor"]);
    }
}
