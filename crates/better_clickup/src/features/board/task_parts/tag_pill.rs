//! The tags of a Task, each a neutral pill.

use clickup::Task;
use gpui_kit::SharedString;

use crate::components::Pill;

/// The names of the tags of `task`, as its pills show them.
pub fn tag_names(task: &Task) -> Vec<SharedString> {
    task.tags.iter().cloned().map(SharedString::from).collect()
}

pub fn tag_pill(name: &str) -> Pill {
    Pill::new(format!("#{name}"))
}
