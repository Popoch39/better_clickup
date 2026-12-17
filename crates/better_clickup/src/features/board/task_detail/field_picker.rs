//! A Custom Field of the Task the drawer shows, as a chip that opens its editor: the menu of its
//! options, the panel it is typed in, or a tick of its box. A field this client reads only shows
//! its value alone. The new value fades in.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use clickup::{CustomField, FieldKind, FieldValue, Task};
use gpui_kit::{
    App, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString, Window,
    div,
};
use jiff::civil::Date;

use super::field_menu::FieldEditor;
use super::field_value::custom_field_value;
use super::property_chip::{chevron, property_chip};
use crate::features::board::state::Board;
use crate::theme::motion::fade_in;

#[derive(IntoElement)]
pub struct FieldPicker {
    board: Entity<Board>,
    task_id: String,
    field: CustomField,
    today: Date,
}

impl FieldPicker {
    /// The chip of `field` of `task` of `board`, as it reads on `today`.
    pub fn new(board: &Entity<Board>, task: &Task, field: &CustomField, today: Date) -> Self {
        Self {
            board: board.clone(),
            task_id: task.id.clone(),
            field: field.clone(),
            today,
        }
    }
}

impl RenderOnce for FieldPicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            board,
            task_id,
            field,
            today,
        } = self;
        let fade = ElementId::NamedInteger(
            SharedString::from(format!("task-field-value-{}", field.id)),
            value_key(&field.value),
        );
        let value = fade_in(div().child(custom_field_value(&field, today)), fade);
        if !FieldEditor::edits(&field) {
            return value.into_any_element();
        }
        let id = SharedString::from(format!("task-field-picker-{}", field.id));
        let chip = property_chip(id.clone()).child(value);
        let chip = if field.kind == FieldKind::Checkbox {
            chip
        } else {
            chip.child(chevron())
        };
        FieldEditor::new(id, &board, &task_id, &field, chip)
            .map_or_else(|| div().into_any_element(), IntoElement::into_any_element)
    }
}

/// Tells one value from another, so that a new one fades in.
fn value_key(value: &Option<FieldValue>) -> u64 {
    let mut hasher = DefaultHasher::new();
    format!("{value:?}").hash(&mut hasher);
    hasher.finish()
}
