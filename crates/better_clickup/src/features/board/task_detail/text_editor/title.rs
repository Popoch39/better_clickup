//! The name of a Task as the title of its drawer or sheet, which edits in place.

use gpui_kit::component::input::Textarea;
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, px, relative, rgb,
};

use super::editor::{TaskText, TaskTextEditor};
use super::surface::{TextLook, edit_frame, editing_frame, resting_frame};
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// Names the name to the tests that click it.
pub const TITLE_SELECTOR: &str = "task-title";
/// How far the frame reaches around the name, which keeps its place in the layout.
const INSET_X: f32 = 8.;
const INSET_Y: f32 = 4.;

#[derive(IntoElement)]
pub struct EditableTitle {
    editor: Entity<TaskTextEditor>,
    task_id: String,
    name: SharedString,
    size: f32,
    line_height: f32,
}

impl EditableTitle {
    /// The name `name` of the Task `task_id`, `size` pixels high on lines `line_height` times
    /// as tall.
    pub fn new(
        editor: &Entity<TaskTextEditor>,
        task_id: &str,
        name: SharedString,
        size: f32,
        line_height: f32,
    ) -> Self {
        Self {
            editor: editor.clone(),
            task_id: task_id.to_owned(),
            name,
            size,
            line_height,
        }
    }
}

impl RenderOnce for EditableTitle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editing = self
            .editor
            .read(cx)
            .is_editing(&self.task_id, TaskText::Name);
        let frame = edit_frame(&TITLE_SELECTOR.into(), TextLook::Plain, editing, window, cx)
            .debug_selector(|| TITLE_SELECTOR.to_owned())
            .mx(px(-INSET_X))
            .my(px(-INSET_Y))
            .px(px(INSET_X - 1.))
            .py(px(INSET_Y - 1.))
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(self.size))
            .line_height(relative(self.line_height));
        if !editing {
            return resting_frame(frame, &self.editor, &self.task_id, TaskText::Name)
                .child(self.name);
        }
        let field = Textarea::new(self.editor.read(cx).field(TaskText::Name))
            .appearance(false)
            .aria_label("Task name")
            .p_0()
            .text_size(px(self.size))
            .line_height(relative(self.line_height))
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(colors().ink));
        editing_frame(frame, &self.editor, TaskText::Name).child(field)
    }
}
