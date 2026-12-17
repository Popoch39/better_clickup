//! The field that takes the name of a new Task, at the end of the column of its Status in the
//! Board view, or of its group in the List view. One field serves the whole board: it shows
//! where the board has it open. Enter creates the Task and leaves the field open for the next
//! one; Enter on an empty field, Escape, or leaving it empty closes it.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div,
};

use super::state::Board;
use super::task_create::blank_task;
use crate::components::TextField;
use crate::theme::motion::rise_in;

const PLACEHOLDER: &str = "Task name, then Enter";

pub struct NewTaskField {
    board: Entity<Board>,
    input: Entity<InputState>,
    _typed: Subscription,
    _board_changed: Subscription,
}

impl NewTaskField {
    pub fn new(board: Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let typed = cx.subscribe_in(&input, window, |field, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => field.create(window, cx),
            InputEvent::Blur => {
                field.close_if_empty(cx);
                cx.notify();
            }
            // The edge and the glow of the field follow the focus.
            InputEvent::Focus => cx.notify(),
            InputEvent::Change => {}
        });
        // A field closed from elsewhere, such as by Escape, opens empty the next time.
        let board_changed = cx.observe_in(&board, window, |field, board, window, cx| {
            let closed = board.read(cx).draft_status().is_none();
            if closed && !field.input.read(cx).value().is_empty() {
                field
                    .input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
        });
        Self {
            board,
            input,
            _typed: typed,
            _board_changed: board_changed,
        }
    }

    /// Creates the Task named in the field, and empties it for the next one; an empty field
    /// closes.
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.input.read(cx).value();
        if name.trim().is_empty() {
            self.board.update(cx, |board, cx| board.close_draft(cx));
            return;
        }
        let created = self.board.update(cx, |board, cx| {
            let status = board.draft_status().map(str::to_owned);
            status.is_some_and(|status| board.create_task(blank_task(&name, &status), cx))
        });
        if created {
            self.input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    /// Closes the field once it lost the keyboard with nothing written in it.
    fn close_if_empty(&mut self, cx: &mut Context<Self>) {
        if self.input.read(cx).value().trim().is_empty() {
            self.board.update(cx, |board, cx| board.close_draft(cx));
        }
    }
}

/// Opens `field` at the Status `status`, and gives it the keyboard.
pub fn open_new_task_field(
    field: &Entity<NewTaskField>,
    status: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let (board, input) = {
        let field = field.read(cx);
        (field.board.clone(), field.input.clone())
    };
    board.update(cx, |board, cx| board.open_draft(status, cx));
    let focus = input.read(cx).focus_handle(cx);
    window.focus(&focus, cx);
}

impl Render for NewTaskField {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        rise_in(
            div()
                .w_full()
                .child(TextField::new("new-task-field", &self.input)),
            "new-task-field",
        )
    }
}
