//! The description of a Task in its drawer or sheet, which edits in place, in Markdown so that
//! its formatting is kept, over the previews of the images laid in it.

use clickup::Attachment;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Div, Entity, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Stateful, Styled as _, Window, div, px, relative, rgb,
};

use super::editor::{TaskText, TaskTextEditor};
use super::surface::{TextLook, description_hint, edit_frame, editing_frame, resting_frame};
use crate::features::board::task_detail::image_previews::ImagePreviews;
use crate::theme::palette::colors;

/// Names the description to the tests that click it.
pub const DESCRIPTION_SELECTOR: &str = "task-description";
/// Names the previews of the images of the description to the tests that look for them.
pub const DESCRIPTION_IMAGES_SELECTOR: &str = "task-description-images";
const TEXT_SIZE: f32 = 14.;
const LINE_HEIGHT: f32 = 1.6;
/// The padding of the well, and how far the frame of a plain description reaches around it.
const WELL_PADDING: f32 = 14.;
const PLAIN_INSET_X: f32 = 10.;
const PLAIN_INSET_Y: f32 = 8.;
/// The space between the description and the previews of its images.
const IMAGES_GAP: f32 = 4.;

#[derive(IntoElement)]
pub struct EditableDescription {
    editor: Entity<TaskTextEditor>,
    task_id: String,
    /// The text, with its line breaks; none for a Task without a description.
    text: Option<SharedString>,
    /// The previews of the images laid in it, under it; a click on one views it whole.
    images: Option<ImagePreviews>,
    look: TextLook,
}

impl EditableDescription {
    /// The description `text` of the Task `task_id`, with the `images` laid in it.
    pub fn new(
        editor: &Entity<TaskTextEditor>,
        task_id: &str,
        text: Option<SharedString>,
        images: &[Attachment],
        look: TextLook,
    ) -> Self {
        Self {
            editor: editor.clone(),
            task_id: task_id.to_owned(),
            text,
            images: ImagePreviews::of(&format!("description-{task_id}"), images),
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
        let frame = if editing {
            self.editing(frame, cx)
        } else {
            self.resting(frame)
        };
        // Out of the frame, so that a click on an image views it rather than editing the text.
        v_flex()
            .gap(px(IMAGES_GAP))
            .child(frame)
            .children(self.images.map(|images| {
                div()
                    .debug_selector(|| DESCRIPTION_IMAGES_SELECTOR.to_owned())
                    .child(images)
            }))
    }
}

impl EditableDescription {
    /// The text in `frame`, which a click turns into its field. A description of images alone
    /// asks for text rather than for a description.
    fn resting(&self, frame: Stateful<Div>) -> Stateful<Div> {
        let frame = resting_frame(frame, &self.editor, &self.task_id, TaskText::Description);
        match (&self.text, &self.images) {
            (Some(text), _) => frame
                .text_color(rgb(colors().text_strong))
                .child(text.clone()),
            (None, Some(_)) => frame
                .text_color(rgb(colors().muted))
                .child("Add text\u{2026}"),
            (None, None) => frame
                .text_color(rgb(colors().muted))
                .child("Add a description\u{2026}"),
        }
    }

    /// The field of the description in `frame`, over the keys that save and give it up.
    fn editing(&self, frame: Stateful<Div>, cx: &App) -> Stateful<Div> {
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
