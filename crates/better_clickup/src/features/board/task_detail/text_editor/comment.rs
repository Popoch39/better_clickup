//! Editing a Comment of the Authorized User in place of its bubble: Enter saves it, Shift+Enter
//! starts a new line, Escape gives the edit up, and a press outside saves it. One per drawer and
//! per sheet, kept across the Tasks it shows: only one Comment is edited at a time.

use gpui_kit::component::h_flex;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Subscription, Window, div, px, rgb,
};

use super::editor::{CancelTextEdit, KEY_CONTEXT};
use crate::components::{KeyCap, focus_glow};
use crate::features::board::state::Board;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// How many lines a long Comment grows to before it scrolls.
const MAX_ROWS: usize = 12;

/// The Comment being edited, on the Task it belongs to.
struct Editing {
    task_id: String,
    comment_id: String,
}

pub struct CommentEditor {
    board: Entity<Board>,
    field: Entity<TextareaState>,
    editing: Option<Editing>,
    _subscriptions: [Subscription; 2],
}

impl CommentEditor {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, MAX_ROWS)
                .submit_on_enter(true)
        });
        // Enter saves, as it posts in the composer; Shift+Enter starts a new line.
        let typed = cx.subscribe(&field, |editor, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                editor.save(cx);
            }
        });
        // The edit belongs to the Task it was started on: it is given up as another opens.
        let board_changed = cx.observe(&board, |editor, board, cx| {
            let selected = board.read(cx).selected_task_id();
            let left = editor
                .editing
                .as_ref()
                .is_some_and(|editing| selected != Some(editing.task_id.as_str()));
            if left {
                editor.cancel(cx);
            }
        });
        Self {
            board,
            field,
            editing: None,
            _subscriptions: [typed, board_changed],
        }
    }

    /// Whether the Comment `comment_id` is being edited.
    pub fn is_editing(&self, comment_id: &str) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|editing| editing.comment_id == comment_id)
    }

    /// Turns the Comment `comment_id` of the selected Task, which says `text`, into the field,
    /// the keyboard at its end, unless the Authorized User may not edit it. Another Comment
    /// being edited is saved first.
    pub fn edit(
        &mut self,
        comment_id: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_editing(comment_id) {
            return;
        }
        self.save(cx);
        let board = self.board.read(cx);
        let Some(task_id) = board.selected_task_id().map(str::to_owned) else {
            return;
        };
        if !board.can_edit_comment(comment_id) {
            return;
        }
        let text = text.to_owned();
        self.field.update(cx, |field, cx| {
            let end = text.len();
            field.set_value(text, window, cx);
            field.set_selected_range(end..end, cx);
            field.focus(window, cx);
        });
        self.editing = Some(Editing {
            task_id,
            comment_id: comment_id.to_owned(),
        });
        cx.notify();
    }

    /// Saves what was typed as the text of the Comment being edited, and turns it back into its
    /// bubble. The board leaves blank text, or text that changes nothing, alone.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let Some(Editing { comment_id, .. }) = self.editing.take() else {
            return;
        };
        let text = self.field.read(cx).value();
        self.board
            .update(cx, |board, cx| board.edit_comment(&comment_id, &text, cx));
        cx.notify();
    }

    /// Gives up the edit: the Comment stays as the board holds it.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.notify();
        }
    }
}

/// The field a Comment is edited in, in the place of its bubble: on the surface, with an accent
/// edge and glow that ease in, and the keys that save and give up the edit under it.
#[derive(IntoElement)]
pub struct CommentField {
    editor: Entity<CommentEditor>,
    radius: f32,
    /// How far the edge and the glow have eased in, from 0 to 1.
    progress: f32,
}

impl CommentField {
    /// The field of `editor`, rounded by `radius` like the bubble, its edge and glow eased in
    /// as far as `progress`: the row eases it from the moment the bubble turns into the field.
    pub fn new(editor: &Entity<CommentEditor>, radius: f32, progress: f32) -> Self {
        Self {
            editor: editor.clone(),
            radius,
            progress,
        }
    }
}

impl RenderOnce for CommentField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let accent: Hsla = rgb(colors().accent).into();
        let border: Hsla = rgb(colors().border).into();
        let glow = self.progress;
        let edge = border.blend(accent.opacity(glow));
        let (cancelling, saving) = (self.editor.clone(), self.editor.clone());
        let field = Textarea::new(self.editor.read(cx).field_state())
            .appearance(false)
            .aria_label("Edit comment")
            .p_0();
        div()
            .mt(px(4.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .key_context(KEY_CONTEXT)
            .on_action(move |_: &CancelTextEdit, _, cx| {
                cancelling.update(cx, |editor, cx| editor.cancel(cx));
            })
            .on_mouse_down_out(move |_, _, cx| {
                saving.update(cx, |editor, cx| editor.save(cx));
            })
            .child(
                div()
                    .relative()
                    .px(px(11.))
                    .py(px(9.))
                    .rounded(px(self.radius))
                    .border_1()
                    .border_color(edge)
                    .bg(rgb(colors().surface))
                    .child(field)
                    .when(glow > 0., |frame| {
                        frame.child(focus_glow(glow, self.radius))
                    }),
            )
            .child(hint().opacity(glow))
    }
}

impl CommentEditor {
    fn field_state(&self) -> &Entity<TextareaState> {
        &self.field
    }
}

/// The keys that save and give up the edit.
fn hint() -> Div {
    h_flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(KeyCap::new("\u{21b5}").outlined())
        .child("to save")
        .child(div().w(px(6.)))
        .child(KeyCap::new("Esc").outlined())
        .child("to cancel")
}
