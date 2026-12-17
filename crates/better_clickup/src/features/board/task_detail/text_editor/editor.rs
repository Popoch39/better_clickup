//! What is being edited, and the fields it is typed in. One per drawer and per sheet, kept
//! across the Tasks it shows: only one text of one Task is edited at a time.

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::{App, AppContext as _, Context, Entity, KeyBinding, Subscription, Window, actions};

use crate::features::board::state::Board;
use crate::features::board::task_edit::editable_description;

actions!(task_text_editor, [CancelTextEdit]);

/// The key context of a field being edited, where Escape gives the edit up rather than closing
/// the drawer or the sheet.
pub(super) const KEY_CONTEXT: &str = "TaskTextEditor";
/// How many lines a long name wraps over before it scrolls.
const NAME_MAX_ROWS: usize = 6;
const DESCRIPTION_MIN_ROWS: usize = 3;
const DESCRIPTION_MAX_ROWS: usize = 18;

/// Escape gives up the edit, from the field being edited.
pub fn bind_task_text_editor_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CancelTextEdit, Some(KEY_CONTEXT))]);
}

/// Which text of a Task is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskText {
    Name,
    Description,
}

/// The text of a Task being edited.
struct Editing {
    task_id: String,
    text: TaskText,
}

pub struct TaskTextEditor {
    board: Entity<Board>,
    name: Entity<TextareaState>,
    description: Entity<TextareaState>,
    editing: Option<Editing>,
    _subscriptions: [Subscription; 3],
}

impl TaskTextEditor {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A name is one line, which wraps: Enter saves it rather than breaking it.
        let name = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, NAME_MAX_ROWS)
                .submit_on_enter(true)
                .placeholder("Task name")
        });
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(DESCRIPTION_MIN_ROWS, DESCRIPTION_MAX_ROWS)
                .placeholder("Add a description\u{2026}")
        });
        let name_typed = cx.subscribe(&name, |editor, _, event: &InputEvent, cx| match event {
            InputEvent::PressEnter { .. } | InputEvent::Blur => editor.save(TaskText::Name, cx),
            InputEvent::Change | InputEvent::Focus => {}
        });
        // Enter starts a new line of the description; Cmd/Ctrl+Enter saves it.
        let description_typed =
            cx.subscribe(
                &description,
                |editor, _, event: &InputEvent, cx| match event {
                    InputEvent::PressEnter {
                        secondary: true, ..
                    }
                    | InputEvent::Blur => editor.save(TaskText::Description, cx),
                    InputEvent::PressEnter { .. } | InputEvent::Change | InputEvent::Focus => {}
                },
            );
        // What was typed belongs to the Task it was typed on, which keeps it as another opens
        // or the Task closes.
        let board_changed = cx.observe(&board, |editor, board, cx| {
            let selected = board.read(cx).selected_task_id();
            let left = editor
                .editing
                .as_ref()
                .filter(|editing| selected != Some(editing.task_id.as_str()))
                .map(|editing| editing.text);
            if let Some(text) = left {
                editor.save(text, cx);
            }
        });
        Self {
            board,
            name,
            description,
            editing: None,
            _subscriptions: [name_typed, description_typed, board_changed],
        }
    }

    /// Whether `text` of the Task `task_id` is being edited.
    pub fn is_editing(&self, task_id: &str, text: TaskText) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|editing| editing.task_id == task_id && editing.text == text)
    }

    /// The field `text` is typed in.
    pub fn field(&self, text: TaskText) -> &Entity<TextareaState> {
        match text {
            TaskText::Name => &self.name,
            TaskText::Description => &self.description,
        }
    }

    /// Turns `text` of the Task `task_id` into its field, as it stands, the keyboard at its
    /// end. Another text being edited is saved first.
    pub fn edit(
        &mut self,
        task_id: &str,
        text: TaskText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_editing(task_id, text) {
            return;
        }
        if let Some(editing) = self.editing.as_ref().map(|editing| editing.text) {
            self.save(editing, cx);
        }
        let Some(value) = self.current_text(task_id, text, cx) else {
            return;
        };
        let field = self.field(text).clone();
        field.update(cx, |field, cx| {
            let end = value.len();
            field.set_value(value, window, cx);
            field.set_selected_range(end..end, cx);
            field.focus(window, cx);
        });
        self.editing = Some(Editing {
            task_id: task_id.to_owned(),
            text,
        });
        cx.notify();
    }

    /// `text` of the Task `task_id` as the board holds it: the description in Markdown, so that
    /// its formatting is kept. None once the board no longer has the Task.
    fn current_text(&self, task_id: &str, text: TaskText, cx: &App) -> Option<String> {
        let task = self.board.read(cx).task(task_id)?;
        Some(match text {
            TaskText::Name => task.name.clone(),
            TaskText::Description => editable_description(task).unwrap_or_default().to_owned(),
        })
    }

    /// Saves what was typed in the field of `text`, if it is the one being edited, and turns it
    /// back into text. The board leaves a text typed back as it was, or a blank name, alone.
    pub fn save(&mut self, text: TaskText, cx: &mut Context<Self>) {
        if self
            .editing
            .as_ref()
            .is_none_or(|editing| editing.text != text)
        {
            return;
        }
        let Some(Editing { task_id, .. }) = self.editing.take() else {
            return;
        };
        let value = self.field(text).read(cx).value();
        self.board.update(cx, |board, cx| match text {
            TaskText::Name => board.rename_task(&task_id, &value, cx),
            TaskText::Description => board.set_description(&task_id, &value, cx),
        });
        cx.notify();
    }

    /// Gives up the edit: the text stays as the board holds it.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.notify();
        }
    }
}
