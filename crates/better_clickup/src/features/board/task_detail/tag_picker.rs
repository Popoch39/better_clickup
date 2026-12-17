//! The tags of the Task the drawer or the sheet shows, as a chip that opens the tag menu. The new
//! set of tags fades in.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use clickup::Task;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use super::property_chip::{chevron, property_chip};
use super::tag_menu::TagMenu;
use crate::features::board::state::Board;
use crate::features::board::task_parts::{tag_names, tag_pill};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

const TAG_ICON_SIZE: f32 = 14.;

#[derive(IntoElement)]
pub struct TagPicker {
    board: Entity<Board>,
    task_id: String,
    tags: Vec<SharedString>,
}

impl TagPicker {
    pub fn new(board: &Entity<Board>, task: &Task) -> Self {
        Self {
            board: board.clone(),
            task_id: task.id.clone(),
            tags: tag_names(task),
        }
    }
}

impl RenderOnce for TagPicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fade = ElementId::NamedInteger("task-tags".into(), tags_key(&self.tags));
        let value = fade_in(div().child(value(&self.tags)), fade);
        let chip = property_chip("task-tag-picker")
            .child(value)
            .child(chevron());
        TagMenu::new("task-tag-menu", &self.board, &self.task_id, chip)
    }
}

/// The tags as pills, or that there is none.
fn value(tags: &[SharedString]) -> AnyElement {
    if tags.is_empty() {
        return h_flex()
            .items_center()
            .gap(px(6.))
            .text_color(rgb(colors().muted))
            .child(Icon::new(IconName::Tag).size(px(TAG_ICON_SIZE)))
            .child("No tags")
            .into_any_element();
    }
    h_flex()
        .items_center()
        .gap(px(4.))
        .children(tags.iter().map(|tag| tag_pill(tag)))
        .into_any_element()
}

/// Tells one set of tags from another, so that a new set fades in.
fn tags_key(tags: &[SharedString]) -> u64 {
    let mut hasher = DefaultHasher::new();
    tags.hash(&mut hasher);
    hasher.finish()
}
