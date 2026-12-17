//! The description of a Task in its drawer or sheet, which edits in place, in Markdown so that
//! its formatting is kept.

use gpui_kit::component::input::Textarea;
use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, px, relative, rgb,
};

use super::editor::{TaskText, TaskTextEditor};
use super::surface::{TextLook, description_hint, edit_frame, editing_frame, resting_frame};
use crate::theme::palette::colors;

/// Names the description to the tests that click it.
pub const DESCRIPTION_SELECTOR: &str = "task-description";
const TEXT_SIZE: f32 = 14.;
const LINE_HEIGHT: f32 = 1.6;
/// The padding of the well, and how far the frame of a plain description reaches around it.
const WELL_PADDING: f32 = 14.;
const PLAIN_INSET_X: f32 = 10.;
const PLAIN_INSET_Y: f32 = 8.;

#[derive(IntoElement)]
pub struct EditableDescription {
    editor: Entity<TaskTextEditor>,
    task_id: String,
    /// The text, with its line breaks; none for a Task without a description.
    text: Option<SharedString>,
    look: TextLook,
}

impl EditableDescription {
    pub fn new(
        editor: &Entity<TaskTextEditor>,
        task_id: &str,
        text: Option<SharedString>,
        look: TextLook,
    ) -> Self {
        Self {
            editor: editor.clone(),
            task_id: task_id.to_owned(),
            text,
            look,
        }
    }
}

impl RenderOnce for EditableDescription {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editing = self
            .editor
            .read(cx)
            .is_editing(&self.task_id, TaskText::Description);
        // The edge of the frame takes a pixel of its padding, so that the text keeps its place.
        let frame = edit_frame(&DESCRIPTION_SELECTOR.into(), self.look, editing, window, cx)
            .debug_selector(|| DESCRIPTION_SELECTOR.to_owned())
            .text_size(px(TEXT_SIZE))
            .line_height(relative(LINE_HEIGHT));
        let frame = match self.look {
            TextLook::Well => frame.p(px(WELL_PADDING - 1.)),
            TextLook::Plain => frame
                .mx(px(-PLAIN_INSET_X))
                .my(px(-PLAIN_INSET_Y))
                .px(px(PLAIN_INSET_X - 1.))
                .py(px(PLAIN_INSET_Y - 1.)),
        };
        if !editing {
            let frame = resting_frame(frame, &self.editor, &self.task_id, TaskText::Description);
            return match self.text {
                Some(text) => frame.text_color(rgb(colors().text_strong)).child(text),
                None => frame
                    .text_color(rgb(colors().muted))
                    .child("Add a description\u{2026}"),
            };
        }
        let field = Textarea::new(self.editor.read(cx).field(TaskText::Description))
            .appearance(false)
            .aria_label("Description")
            .p_0()
            .text_size(px(TEXT_SIZE))
            .line_height(relative(LINE_HEIGHT))
            .text_color(rgb(colors().text_strong));
        editing_frame(frame, &self.editor, TaskText::Description).child(
            v_flex()
                .gap(px(10.))
                .child(field)
                .child(description_hint(cx)),
        )
    }
}
