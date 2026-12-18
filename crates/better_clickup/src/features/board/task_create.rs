//! Creating a Task on the board, before ClickUp confirms it: the Task shows at once at the end
//! of its column, then settles on the Task ClickUp created, or leaves if ClickUp refuses it.

use clickup::{BoardContent, NewTask, Subtask, SubtaskProgress, Task};

use super::columns::insert_in_order;

/// A Task created on the board and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskCreation {
    /// The id the Task shows under until ClickUp gives it its own.
    pub local_id: String,
    pub name: String,
    /// What ClickUp is asked to create.
    pub request: NewTask,
}

impl TaskCreation {
    /// Shows `task` at once under `local_id`, its name and description trimmed, after every Task
    /// of the board, so last in its column. Nothing is created for a blank name or a Status the
    /// board does not have.
    pub fn apply(content: &mut BoardContent, local_id: String, mut task: Task) -> Option<Self> {
        task.name = task.name.trim().to_owned();
        if task.name.is_empty() || content.status_of(&task).is_none() {
            return None;
        }
        task.description = task
            .description
            .as_deref()
            .map(str::trim)
            .filter(|description| !description.is_empty())
            .map(str::to_owned);
        task.id.clone_from(&local_id);
        task.order_index = content
            .tasks
            .iter()
            .map(|task| task.order_index)
            .fold(0., f64::max)
            + 1.;
        let creation = Self {
            local_id,
            name: task.name.clone(),
            request: request_for(&task),
        };
        content.tasks.push(task);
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
}

/// A Subtask created from the card of its parent and not yet confirmed by ClickUp.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtaskCreation {
    /// The id the Subtask shows under until ClickUp gives it its own.
    pub local_id: String,
    pub parent_id: String,
    pub name: String,
    /// What ClickUp is asked to create.
    pub request: NewTask,
}

impl SubtaskCreation {
    /// Shows a Subtask named `name`, trimmed, at once under `local_id`, last of those of the
    /// Task `parent_id`. It starts at the first Status of the List, as a Task ClickUp is given
    /// no Status for does. Nothing is created for a blank name, for a Task the board does not
    /// have at the top level, or on a board of no Status.
    pub fn apply(
        content: &mut BoardContent,
        local_id: String,
        parent_id: &str,
        name: &str,
    ) -> Option<Self> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let status = content.statuses.first()?.clone();
        let parent = content.tasks.iter_mut().find(|task| task.id == parent_id)?;
        let mut task = blank_task(name, &status.name);
        task.id.clone_from(&local_id);
        let request = NewTask {
            parent: Some(parent_id.to_owned()),
            ..request_for(&task)
        };
        parent.subtask_list.push(Subtask { status, task });
        parent.subtasks = SubtaskProgress::of(&parent.subtask_list);
        Some(Self {
            local_id,
            parent_id: parent_id.to_owned(),
            name: name.to_owned(),
            request,
        })
    }

    /// Replaces the Subtask shown with `created`, the Subtask as ClickUp holds it. A Refresh may
    /// have brought it in already, which leaves it once.
    pub fn settle(&self, content: &mut BoardContent, created: Task) {
        let status = content.status_of(&created).cloned();
        let Some(parent) = content
            .tasks
            .iter_mut()
            .find(|task| task.id == self.parent_id)
        else {
            return;
        };
        parent
            .subtask_list
            .retain(|subtask| subtask.task.id != self.local_id);
        let known = parent
            .subtask_list
            .iter()
            .any(|subtask| subtask.task.id == created.id);
        if let Some(status) = status.filter(|_| !known) {
            parent.subtask_list.push(Subtask {
                status,
                task: created,
            });
        }
        parent.subtasks = SubtaskProgress::of(&parent.subtask_list);
    }

    /// Takes the Subtask shown away, after ClickUp refused to create it.
    pub fn refuse(&self, content: &mut BoardContent) {
        if let Some(parent) = content
            .tasks
            .iter_mut()
            .find(|task| task.id == self.parent_id)
        {
            parent
                .subtask_list
                .retain(|subtask| subtask.task.id != self.local_id);
            parent.subtasks = SubtaskProgress::of(&parent.subtask_list);
        }
    }
}

/// A Task named `name` at the Status `status`, with nothing else yet, to fill in and create.
pub fn blank_task(name: &str, status: &str) -> Task {
    Task {
        id: String::new(),
        custom_id: None,
        name: name.to_owned(),
        status: status.to_owned(),
        order_index: 0.,
        priority: None,
        start_date: None,
        due_date: None,
        assignees: Vec::new(),
        tags: Vec::new(),
        time_estimate: None,
        time_spent: None,
        points: None,
        space_id: None,
        custom_fields: Vec::new(),
        subtasks: SubtaskProgress::default(),
        subtask_list: Vec::new(),
        checklists: Vec::new(),
        description: None,
        markdown_description: None,
        updated_at: None,
        created_at: None,
        creator: None,
        closed_at: None,
        done_at: None,
    }
}

/// What ClickUp is asked to create for `task`.
fn request_for(task: &Task) -> NewTask {
    NewTask {
        name: task.name.clone(),
        status: task.status.clone(),
        description: task.description.clone(),
        priority: task.priority,
        start_date: task.start_date,
        due_date: task.due_date,
        assignees: task.assignees.iter().map(|user| user.id.clone()).collect(),
        parent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::columns::tasks_by_status;
    use crate::features::board::fixtures::{status, task, user};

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
        TaskCreation::apply(content, "local-1".to_owned(), blank_task(name, status))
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
    fn asks_clickup_for_what_the_task_was_given() {
        let mut content = board();
        let mut task = blank_task("Write the notes", "to do");
        task.priority = Some(clickup::Priority::High);
        task.description = Some("  For 0.3 \n".to_owned());
        task.assignees = vec![user("183", "Maya Chen")];

        let creation =
            TaskCreation::apply(&mut content, "local-1".to_owned(), task).expect("the Task shows");

        let expected = NewTask {
            name: "Write the notes".to_owned(),
            status: "to do".to_owned(),
            description: Some("For 0.3".to_owned()),
            priority: Some(clickup::Priority::High),
            assignees: vec!["183".to_owned()],
            ..NewTask::default()
        };
        assert_eq!(creation.request, expected);
    }

    #[test]
    fn a_blank_description_is_none() {
        let mut content = board();
        let mut task = blank_task("Write the notes", "to do");
        task.description = Some(" \n ".to_owned());

        let creation =
            TaskCreation::apply(&mut content, "local-1".to_owned(), task).expect("the Task shows");

        assert_eq!(creation.request.description, None);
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

    /// The ids of the Subtasks of the Task `parent_id`, in their order.
    fn subtasks_of<'a>(content: &'a BoardContent, parent_id: &str) -> Vec<&'a str> {
        content
            .tasks
            .iter()
            .find(|task| task.id == parent_id)
            .map(|task| {
                task.subtask_list
                    .iter()
                    .map(|subtask| subtask.task.id.as_str())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn create_subtask(content: &mut BoardContent, name: &str) -> Option<SubtaskCreation> {
        SubtaskCreation::apply(content, "local-1".to_owned(), "b", name)
    }

    #[test]
    fn shows_the_new_subtask_at_once_last_under_its_parent() {
        let mut content = board();

        create_subtask(&mut content, "Write the notes").expect("the Subtask shows");

        assert_eq!(subtasks_of(&content, "b"), ["local-1"]);
    }

    #[test]
    fn counts_the_new_subtask_in_the_progress_of_its_parent() {
        let mut content = board();

        create_subtask(&mut content, "Write the notes").expect("the Subtask shows");

        let total = content.task("b").map(|task| task.subtasks.total);
        assert_eq!(total, Some(1));
    }

    #[test]
    fn asks_clickup_for_a_subtask_of_its_parent_at_the_first_status() {
        let mut content = board();

        let creation =
            create_subtask(&mut content, " Write the notes ").expect("the Subtask shows");

        let expected = NewTask {
            name: "Write the notes".to_owned(),
            status: "to do".to_owned(),
            parent: Some("b".to_owned()),
            ..NewTask::default()
        };
        assert_eq!(creation.request, expected);
    }

    #[test]
    fn creates_no_subtask_for_a_blank_name() {
        let mut content = board();

        let creation = create_subtask(&mut content, "  ");

        assert_eq!((creation, content), (None, board()));
    }

    #[test]
    fn creates_no_subtask_of_a_task_the_board_does_not_have() {
        let mut content = board();

        let creation = SubtaskCreation::apply(&mut content, "local-1".to_owned(), "z", "Notes");

        assert_eq!((creation, content), (None, board()));
    }

    #[test]
    fn settles_on_the_subtask_clickup_created() {
        let mut content = board();
        let creation = create_subtask(&mut content, "Write the notes").expect("the Subtask shows");

        creation.settle(&mut content, task("x", "to do", 9.));

        assert_eq!(subtasks_of(&content, "b"), ["x"]);
    }

    #[test]
    fn settles_once_on_a_subtask_a_refresh_already_brought_in() {
        let mut content = board();
        let creation = create_subtask(&mut content, "Write the notes").expect("the Subtask shows");
        let status = content.statuses[0].clone();
        if let Some(parent) = content.tasks.iter_mut().find(|task| task.id == "b") {
            parent.subtask_list.push(Subtask {
                status,
                task: task("x", "to do", 9.),
            });
        }

        creation.settle(&mut content, task("x", "to do", 9.));

        assert_eq!(subtasks_of(&content, "b"), ["x"]);
    }

    #[test]
    fn takes_the_new_subtask_away_when_clickup_refuses_it() {
        let mut content = board();
        let creation = create_subtask(&mut content, "Write the notes").expect("the Subtask shows");

        creation.refuse(&mut content);

        assert_eq!(content, board());
    }

    #[test]
    fn takes_the_new_task_away_when_clickup_refuses_it() {
        let mut content = board();
        let creation = create(&mut content, "Write the notes", "to do").expect("the Task shows");

        creation.refuse(&mut content);

        assert_eq!(content, board());
    }
}
