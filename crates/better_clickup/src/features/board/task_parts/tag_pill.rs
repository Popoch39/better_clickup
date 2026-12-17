//! The tags of a Task, each a pill tinted with the colour ClickUp gives it, or neutral without one.

use clickup::Task;
use gpui_kit::{SharedString, Styled as _};

use crate::components::Pill;
use crate::theme::palette::clickup_tint;

/// A tag of a Task as its pill shows it: its name, and the colour ClickUp gives it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TagLabel {
    name: SharedString,
    color: Option<SharedString>,
}

/// The tags of `task`, as their pills show them.
pub fn tag_labels(task: &Task) -> Vec<TagLabel> {
    task.tags
        .iter()
        .map(|tag| TagLabel {
            name: SharedString::from(tag.name.clone()),
            color: tag.background.clone().map(SharedString::from),
        })
        .collect()
}

pub fn tag_pill(tag: &TagLabel) -> Pill {
    let pill = Pill::new(format!("#{}", tag.name));
    match clickup_tint(tag.color.as_deref()) {
        Some(tint) => pill.bg(tint.fill).text_color(tint.text),
        None => pill,
    }
}
