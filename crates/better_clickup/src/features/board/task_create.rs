//! Creating a Task on the board, before ClickUp confirms it: the Task shows at once at the end
//! of its column, then settles on the Task ClickUp created, or leaves if ClickUp refuses it.

use clickup::{BoardContent, SubtaskProgress, Task};

use super::columns::insert_in_order;

/// A Task created on the board and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskCreation {
    /// The id the Task shows under until ClickUp gives it its own.
    pub local_id: String,
    pub name: String,
    /// The name of the Status the Task is created at.
    pub status: String,
}

impl TaskCreation {
    /// Shows a Task named `name`, trimmed, at the Status `status` at once, under `local_id`,
    /// after every Task of the board, so last in its column. Nothing is created for a blank name
    /// or a Status the board does not have.
    pub fn apply(
        content: &mut BoardContent,
        local_id: String,
        name: &str,
        status: &str,
    ) -> Option<Self> {
        let name = name.trim();
        if name.is_empty() || !content.statuses.iter().any(|shown| shown.name == status) {
            return None;
        }
        let last = content
            .tasks
            .iter()
            .map(|task| task.order_index)
            .fold(0., f64::max);
        let creation = Self {
            local_id,
            name: name.to_owned(),
            status: status.to_owned(),
        };
        content.tasks.push(creation.local_task(last + 1.));
        Some(creation)
    }

    /// Replaces the Task shown with `created`, the Task as ClickUp holds it, at the place of its
    /// order index. A Refresh may have brought it in already, which leaves it once.
    pub fn settle(&self, content: &mut BoardContent, created: Task) {
        self.remove_from(content);
        if content.task(&created.id).is_none() {
            insert_in_order(content, created);
        }
    }

    /// Takes the Task shown away, after ClickUp refused to create it.
    pub fn refuse(&self, content: &mut BoardContent) {
        self.remove_from(content);
    }

    fn remove_from(&self, content: &mut BoardContent) {
        content.tasks.retain(|task| task.id != self.local_id);
    }

    /// The Task as it shows until ClickUp answers, at `order_index`: its name at its Status,
    /// and nothing else yet.
    fn local_task(&self, order_index: f64) -> Task {
        Task {
            id: self.local_id.clone(),
            custom_id: None,
            name: self.name.clone(),
            status: self.status.clone(),
            order_index,
            priority: None,
            start_date: None,
            due_date: None,
            assignees: Vec::new(),
            tags: Vec::new(),
            subtasks: SubtaskProgress::default(),
            subtask_list: Vec::new(),
            checklists: Vec::new(),
            description: None,
            updated_at: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::columns::tasks_by_status;
    use crate::features::board::fixtures::{status, task};

    /// A board of two Statuses: "a" and "c" to do, "b" in progress.
    fn board() -> BoardContent {
        BoardContent {
            statuses: vec![status("to do"), status("in progress")],
            tasks: vec![
                task("a", "to do", 1.),
                task("b", "in progress", 2.),
                task("c", "to do", 3.),
            ],
        }
    }

    /// The ids of the Tasks of the column of `status`, in its order.
    fn column<'a>(content: &'a BoardContent, status: &str) -> Vec<&'a str> {
        tasks_by_status(content)
            .into_iter()
            .find(|column| column.status.name == status)
            .map(|column| column.tasks.iter().map(|task| task.id.as_str()).collect())
            .unwrap_or_default()
    }

    fn create(content: &mut BoardContent, name: &str, status: &str) -> Option<TaskCreation> {
        TaskCreation::apply(content, "local-1".to_owned(), name, status)
    }

    #[test]
    fn shows_the_new_task_at_once_at_the_end_of_its_column() {
        let mut content = board();

        create(&mut content, "Write the notes", "in progress").expect("the Task shows");

        assert_eq!(column(&content, "in progress"), ["b", "local-1"]);
    }

    #[test]
    fn names_the_new_task_without_the_spaces_around_its_name() {
        let mut content = board();

        create(&mut content, "  Write the notes ", "to do").expect("the Task shows");

        let name = content.task("local-1").map(|task| task.name.as_str());
        assert_eq!(name, Some("Write the notes"));
    }

    #[test]
    fn creates_nothing_for_a_blank_name() {
        let mut content = board();

        let creation = create(&mut content, " \t ", "to do");

        assert_eq!((creation, content), (None, board()));
    }

    #[test]
    fn creates_nothing_at_a_status_the_board_does_not_have() {
        let mut content = board();

        let creation = create(&mut content, "Write the notes", "archived");

        assert_eq!((creation, content), (None, board()));
    }

    #[test]
    fn settles_on_the_task_clickup_created_at_the_place_of_its_order_index() {
        let mut content = board();
        let creation = create(&mut content, "Write the notes", "to do").expect("the Task shows");

        creation.settle(&mut content, task("x", "to do", 2.));

        assert_eq!(column(&content, "to do"), ["a", "x", "c"]);
    }

    #[test]
    fn settles_once_on_a_task_a_refresh_already_brought_in() {
        let mut content = board();
        let creation = create(&mut content, "Write the notes", "to do").expect("the Task shows");
        insert_in_order(&mut content, task("x", "to do", 4.));

        creation.settle(&mut content, task("x", "to do", 4.));

        assert_eq!(column(&content, "to do"), ["a", "c", "x"]);
    }

    #[test]
    fn takes_the_new_task_away_when_clickup_refuses_it() {
        let mut content = board();
        let creation = create(&mut content, "Write the notes", "to do").expect("the Task shows");

        creation.refuse(&mut content);

        assert_eq!(content, board());
    }
}
