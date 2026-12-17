//! The field a card opens in place, to rename its Task or to name a new Subtask of it. One field
//! serves a column: it shows on the card it is open on. Enter renames the Task and closes, or
//! creates the Subtask and stays open for the next one. Escape closes it, as leaving it does,
//! except that leaving a field of a new Subtask with a name typed keeps it open.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Render, Styled as _, Subscription, Window, div,
};

use super::state::Board;
use super::view::Cancel;
use crate::components::TextField;
use crate::theme::motion::rise_in;

const RENAME_PLACEHOLDER: &str = "Task name";
const SUBTASK_PLACEHOLDER: &str = "Subtask name, then Enter";

/// What the field of a card is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardEdit {
    /// Renaming the Task of the card, in place of its name.
    Rename,
    /// Naming a new Subtask of the Task of the card, at its foot.
    Subtask,
}

pub struct CardField {
    board: Entity<Board>,
    /// The focus of the Board view, given back as the field closes, so that Escape still reaches
    /// the view.
    board_focus: FocusHandle,
    /// The Task whose card the field is open on, and what for.
    open: Option<(String, CardEdit)>,
    /// The field the name is typed in, made as the field first opens: most columns never open it.
    input: Option<Entity<InputState>>,
    _typed: Option<Subscription>,
}

impl CardField {
    pub fn new(board: Entity<Board>, board_focus: FocusHandle) -> Self {
        Self {
            board,
            board_focus,
            open: None,
            input: None,
            _typed: None,
        }
    }

    /// What the field is open for on the card of the Task `task_id`, if it is open there.
    pub fn open_on(&self, task_id: &str) -> Option<CardEdit> {
        self.open
            .as_ref()
            .filter(|(open_on, _)| open_on == task_id)
            .map(|(_, edit)| *edit)
    }

    /// Opens the field on the card of the Task `task_id` for `edit`, and gives it the keyboard:
    /// holding the name of the Task, selected, to rename it; empty for a new Subtask.
    pub fn open(
        &mut self,
        task_id: &str,
        edit: CardEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (value, placeholder) = match edit {
            CardEdit::Rename => {
                let name = self
                    .board
                    .read(cx)
                    .task(task_id)
                    .map(|task| task.name.clone());
                (name.unwrap_or_default(), RENAME_PLACEHOLDER)
            }
            CardEdit::Subtask => (String::new(), SUBTASK_PLACEHOLDER),
        };
        self.open = Some((task_id.to_owned(), edit));
        let input = self.input(window, cx);
        input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(value, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// The field the name is typed in, made the first time.
    fn input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = &self.input {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx));
        let typed = cx.subscribe_in(&input, window, |field, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => field.submit(window, cx),
            InputEvent::Blur => field.leave(cx),
            // The edge and the glow of the field follow the focus.
            InputEvent::Focus => cx.notify(),
            InputEvent::Change => {}
        });
        self.input = Some(input.clone());
        self._typed = Some(typed);
        input
    }

    /// The name typed, trimmed.
    fn typed(&self, cx: &Context<Self>) -> String {
        self.input
            .as_ref()
            .map(|input| input.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }

    /// Enter renames the Task and closes the field, or creates the Subtask named and empties the
    /// field for the next one. An empty field closes.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((task_id, edit)) = self.open.clone() else {
            return;
        };
        let name = self.typed(cx);
        match edit {
            CardEdit::Rename => {
                self.rename(&task_id, &name, cx);
                self.close(window, cx);
            }
            CardEdit::Subtask if name.is_empty() => self.close(window, cx),
            CardEdit::Subtask => {
                let created = self
                    .board
                    .update(cx, |board, cx| board.create_subtask(&task_id, &name, cx));
                if let Some(input) = self.input.as_ref().filter(|_| created) {
                    input.update(cx, |input, cx| input.set_value("", window, cx));
                }
            }
        }
    }

    /// Renames the Task `task_id` to `name`, unless it already has that name.
    fn rename(&self, task_id: &str, name: &str, cx: &mut Context<Self>) {
        let unchanged = self
            .board
            .read(cx)
            .task(task_id)
            .is_some_and(|task| task.name == name);
        if !unchanged {
            self.board
                .update(cx, |board, cx| board.rename_task(task_id, name, cx));
        }
    }

    /// Leaving the field keeps a new name, and closes it, unless a new Subtask is named in it.
    fn leave(&mut self, cx: &mut Context<Self>) {
        let Some((task_id, edit)) = self.open.clone() else {
            return;
        };
        let name = self.typed(cx);
        match edit {
            CardEdit::Rename => {
                self.rename(&task_id, &name, cx);
                self.open = None;
                cx.notify();
            }
            CardEdit::Subtask if name.is_empty() => {
                self.open = None;
                cx.notify();
            }
            CardEdit::Subtask => cx.notify(),
        }
    }

    /// Closes the field without a change, and gives the keyboard back to the Board view.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            window.focus(&self.board_focus, cx);
            cx.notify();
        }
    }
}

impl Render for CardField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(input) = self.input.clone().filter(|_| self.open.is_some()) else {
            return div().into_any_element();
        };
        let field = div()
            .w_full()
            .on_action(cx.listener(|field, _: &Cancel, window, cx| field.close(window, cx)))
            // A press in the field is not a press on its card, which would open or drag it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(TextField::new("card-field", &input));
        rise_in(field, "card-field").into_any_element()
    }
}
