//! What the header says about the whole List: how many of its Tasks are done, and who works in
//! it.

use std::collections::HashSet;

use clickup::{BoardContent, User};

/// How many top-level Tasks of the List are at a done Status, out of all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListProgress {
    pub done: usize,
    pub total: usize,
}

/// How far the List is. A Task at a Status the board does not have counts as not done.
pub fn list_progress(content: &BoardContent) -> ListProgress {
    let done_statuses: HashSet<&str> = content
        .statuses
        .iter()
        .filter(|status| status.is_done())
        .map(|status| status.name.as_str())
        .collect();
    let done = content
        .tasks
        .iter()
        .filter(|task| done_statuses.contains(task.status.as_str()))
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
    use clickup::{Status, StatusKind, SubtaskProgress, Task};

    use super::*;

    fn status(name: &str, kind: StatusKind) -> Status {
        Status {
            name: name.to_owned(),
            color: None,
            kind,
        }
    }

    fn user(id: &str, username: &str) -> User {
        User {
            id: id.to_owned(),
            username: username.to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    fn task(id: &str, status: &str, assignees: Vec<User>) -> Task {
        Task {
            id: id.to_owned(),
            custom_id: None,
            name: format!("Task {id}"),
            status: status.to_owned(),
            order_index: 0.,
            priority: None,
            due_date: None,
            assignees,
            tags: Vec::new(),
            subtasks: SubtaskProgress::default(),
            description: None,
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
