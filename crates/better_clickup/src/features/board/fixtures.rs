//! Tasks, Statuses and users for the tests of the board, built in one place.

use clickup::{Status, StatusKind, Subtask, SubtaskProgress, Task, User};

/// A Status of no colour, of a kind between the first and the last.
pub fn status(name: &str) -> Status {
    Status {
        name: name.to_owned(),
        color: None,
        kind: StatusKind::Custom,
    }
}

/// A Status of no colour, of the kind `kind`.
pub fn status_of_kind(name: &str, kind: StatusKind) -> Status {
    Status {
        kind,
        ..status(name)
    }
}

/// The Task `id`, named after it, at the Status `status` and the place `order_index`, with
/// nothing else set.
pub fn task(id: &str, status: &str, order_index: f64) -> Task {
    Task {
        id: id.to_owned(),
        custom_id: None,
        name: format!("Task {id}"),
        status: status.to_owned(),
        order_index,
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

/// `parent` with the Subtasks `subtasks`, each at its Status, and how far they are.
pub fn with_subtasks(parent: Task, subtasks: &[(&str, Status)]) -> Task {
    let subtask_list: Vec<Subtask> = subtasks
        .iter()
        .map(|(id, status)| Subtask {
            task: task(id, &status.name, 0.),
            status: status.clone(),
        })
        .collect();
    Task {
        subtasks: SubtaskProgress::of(&subtask_list),
        subtask_list,
        ..parent
    }
}

/// The user `id`, called `username`, with no initials, colour or picture.
pub fn user(id: &str, username: &str) -> User {
    User {
        id: id.to_owned(),
        username: username.to_owned(),
        initials: None,
        color: None,
        avatar_url: None,
    }
}
