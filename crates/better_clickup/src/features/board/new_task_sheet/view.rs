//! The sheet a new Task is filled in on: a panel standing a little under the top of the window,
//! the window dimmed behind it, which comes in and leaves as the sheet of a Task does. Enter in
//! the name, Cmd/Ctrl+Enter anywhere, or its button creates the Task, which then rises into its
//! column; Escape, the scrim or Cancel close it. A view of its own, cached by the shell over the
//! whole window: a frame of the sheet draws it again, and not the board under it.

use gpui_kit::base::{Easing, Presence, Transition};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, StyleRefinement,
    Styled as _, Subscription, Window, actions, div, px, rgb,
};

use super::chips::DraftChips;
use super::parts::{create_shortcut, description_field, footer, name_field, scrim, top_bar};
use crate::features::board::sheet::{SheetFrame, WINDOW_MARGIN, sheet_frame, top};
use crate::features::board::state::Board;
use crate::features::board::task_draft::TaskDraft;
use crate::theme::metrics::{RADIUS_PANEL, sheet_shadow};
use crate::theme::motion::{OVERLAY, SLOW, ease_control};
use crate::theme::palette::colors;

actions!(new_task_sheet, [CloseNewTask]);

const KEY_CONTEXT: &str = "NewTaskSheet";
const WIDTH: f32 = 640.;
const DESCRIPTION_MIN_ROWS: usize = 3;
const DESCRIPTION_MAX_ROWS: usize = 12;

/// Escape closes the sheet, from whichever of its fields has the keyboard.
pub fn bind_new_task_sheet_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseNewTask, Some(KEY_CONTEXT))]);
}

pub struct NewTaskSheet {
    board: Entity<Board>,
    /// The Status, priority, dates and assignees of the Task being filled in.
    draft: Entity<TaskDraft>,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    /// Where the keyboard goes back to once the sheet closes: the board.
    board_focus: FocusHandle,
    open: bool,
    _subscriptions: [Subscription; 4],
}

impl NewTaskSheet {
    pub fn new(
        board: Entity<Board>,
        board_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let draft = cx.new(|_| TaskDraft::new());
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Task name"));
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(DESCRIPTION_MIN_ROWS, DESCRIPTION_MAX_ROWS)
                .placeholder("Add a description\u{2026}")
        });
        let name_typed = cx.subscribe_in(&name, window, |sheet, _, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => sheet.create(window, cx),
                // The button that creates the Task follows its name.
                InputEvent::Change => cx.notify(),
                InputEvent::Focus | InputEvent::Blur => {}
            }
        });
        // Enter starts a new line of the description; Cmd/Ctrl+Enter creates the Task.
        let description_typed =
            cx.subscribe_in(&description, window, |sheet, _, event, window, cx| {
                if let InputEvent::PressEnter {
                    secondary: true, ..
                } = event
                {
                    sheet.create(window, cx);
                }
            });
        // A cached view draws again only once it is notified: reading is not enough.
        let draft_changed = cx.observe(&draft, |_, _, cx| cx.notify());
        let board_changed = cx.observe(&board, |sheet, _, cx| {
            if sheet.open {
                cx.notify();
            }
        });
        Self {
            board,
            draft,
            name,
            description,
            board_focus,
            open: false,
            _subscriptions: [name_typed, description_typed, draft_changed, board_changed],
        }
    }

    /// Where the sheet lies: over the whole window. A cached view is laid out from this style,
    /// not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens on a blank Task at the Status `status`, or at the first Status of the List when
    /// none, the keyboard in its name. Nothing opens before the board has loaded.
    pub fn open(&mut self, status: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let status = {
            let statuses = self.board.read(cx).statuses();
            status
                .map(str::to_owned)
                .or_else(|| statuses.first().map(|status| status.name.clone()))
        };
        let Some(status) = status else {
            return;
        };
        self.draft.update(cx, |draft, cx| draft.reset(&status, cx));
        self.name
            .update(cx, |name, cx| name.set_value("", window, cx));
        self.description
            .update(cx, |description, cx| description.set_value("", window, cx));
        // The people the Task can be assigned to, ready by the time its chip is opened.
        self.board.update(cx, |board, cx| board.load_members(cx));
        self.open = true;
        let focus = self.name.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Closes the sheet, the keyboard back on the board.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            window.focus(&self.board_focus, cx);
            cx.notify();
        }
    }

    /// Creates the Task as it is filled in, and closes; a Task without a name stays to be named.
    pub fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value();
        if name.trim().is_empty() {
            let focus = self.name.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            return;
        }
        let mut task = self.draft.read(cx).task().clone();
        task.name = name.to_string();
        task.description = Some(self.description.read(cx).value().to_string());
        let created = self
            .board
            .update(cx, |board, cx| board.create_task(task, cx));
        if created {
            self.close(window, cx);
        }
    }

    fn close_action(&mut self, _: &CloseNewTask, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
    }

    /// The name, the description and the chips, which follow the panel a beat later, as
    /// `frame` says.
    fn content(&self, frame: &SheetFrame, cx: &App) -> Div {
        v_flex()
            .relative()
            .top(px(frame.content_offset))
            .opacity(frame.content_opacity)
            .gap(px(14.))
            .px(px(28.))
            .pt(px(10.))
            .pb(px(22.))
            .child(name_field(&self.name))
            .child(description_field(&self.description))
            .child(
                div()
                    .pt(px(6.))
                    .child(DraftChips::new(&self.board, &self.draft, cx)),
            )
    }
}

impl Render for NewTaskSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.open;
        // As the sheet of a Task: slower in than out, each part easing on its own stretch of
        // an even clock.
        let duration = if open { SLOW } else { OVERLAY };
        let presence = Presence::new("new-task-sheet", open)
            .transition(Transition::new(duration).easing(Easing::Linear))
            .sample(window, cx);
        let layer = div().size_full();
        if !presence.should_render() {
            return layer;
        }
        let frame = sheet_frame(presence.progress);
        let named = !self.name.read(cx).value().trim().is_empty();
        let ready = ease_control("new-task-ready", if named { 1. } else { 0. }, window, cx);
        let sheet = cx.entity();
        let list_name = self.board.read(cx).list().name.clone().into();
        let panel = v_flex()
            .relative()
            .top(px(frame.surface_offset))
            .opacity(frame.surface_opacity)
            .w(px(WIDTH))
            .max_w_full()
            .overflow_hidden()
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .shadow(sheet_shadow(frame.lift))
            .text_color(rgb(colors().ink))
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::close_action))
            // A click on the panel is not one on the scrim under it.
            .when(open, |panel| panel.occlude())
            .child(top_bar(list_name, &sheet))
            .child(self.content(&frame, cx))
            .child(footer(create_shortcut(cx), ready, &sheet));
        layer
            .flex()
            .flex_col()
            .items_center()
            .pt(top(window))
            .px(px(WINDOW_MARGIN))
            .child(scrim(&sheet, open, frame.scrim))
            .child(panel)
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Priority, Task};
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::{BoardState, loaded_board};

    /// The sheet alone in a window, over a board of a "to do" and a "done" Status, open at its
    /// first Status with the keyboard in the name.
    fn open_sheet(
        cx: &mut TestAppContext,
    ) -> (Entity<NewTaskSheet>, Entity<Board>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do"), status("done")],
                tasks: vec![task("a", "done", 0.)],
            },
        );
        let sheet_board = board.clone();
        let (sheet, cx) = cx.add_window_view(|window, cx| {
            NewTaskSheet::new(sheet_board, cx.focus_handle(), window, cx)
        });
        cx.update(|_, cx| bind_new_task_sheet_keys(cx));
        sheet.update_in(cx, |sheet, window, cx| sheet.open(None, window, cx));
        cx.run_until_parked();
        (sheet, board, cx)
    }

    fn is_open(sheet: &Entity<NewTaskSheet>, cx: &VisualTestContext) -> bool {
        sheet.read_with(cx, |sheet, _| sheet.is_open())
    }

    /// The Task the board shows last, read as soon as it was created, before ClickUp answers.
    fn created_with(
        sheet: &Entity<NewTaskSheet>,
        name: &str,
        cx: &mut VisualTestContext,
    ) -> Option<Task> {
        let name = name.to_owned();
        sheet.update_in(cx, |sheet, window, cx| {
            sheet
                .name
                .update(cx, |input, cx| input.set_value(name, window, cx));
            sheet.create(window, cx);
            match sheet.board.read(cx).state() {
                BoardState::Loaded(content) => content.tasks.last().cloned(),
                BoardState::Loading | BoardState::Failed(_) => None,
            }
        })
    }

    #[test]
    fn opens_at_the_first_status_of_the_list() {
        let mut cx = TestAppContext::single();
        let (sheet, _, cx) = open_sheet(&mut cx);

        let status = sheet.read_with(cx, |sheet, cx| sheet.draft.read(cx).task().status.clone());

        assert_eq!(status, "to do");
    }

    #[test]
    fn the_task_is_created_with_what_its_chips_set() {
        let mut cx = TestAppContext::single();
        let (sheet, _, cx) = open_sheet(&mut cx);
        sheet.update(cx, |sheet, cx| {
            sheet.draft.update(cx, |draft, cx| {
                draft.set_status("done", cx);
                draft.set_priority(Some(Priority::High), cx);
            });
        });

        let created = created_with(&sheet, "Write the notes", cx)
            .map(|task| (task.name, task.status, task.priority));

        let expected = (
            "Write the notes".to_owned(),
            "done".to_owned(),
            Some(Priority::High),
        );
        assert_eq!(created, Some(expected));
    }

    #[test]
    fn the_sheet_closes_once_the_task_is_created() {
        let mut cx = TestAppContext::single();
        let (sheet, _, cx) = open_sheet(&mut cx);

        created_with(&sheet, "Write the notes", cx);

        assert!(!is_open(&sheet, cx));
    }

    #[test]
    fn a_task_without_a_name_is_not_created_and_the_sheet_stays() {
        let mut cx = TestAppContext::single();
        let (sheet, _, cx) = open_sheet(&mut cx);

        let created = created_with(&sheet, "   ", cx);

        assert_eq!(created.map(|task| task.id), Some("a".to_owned()));
        assert!(is_open(&sheet, cx));
    }

    #[test]
    fn enter_in_the_name_creates_the_task() {
        let mut cx = TestAppContext::single();
        let (sheet, _, cx) = open_sheet(&mut cx);

        cx.simulate_keystrokes("x enter");

        assert!(!is_open(&sheet, cx));
    }

    #[test]
    fn escape_closes_the_sheet() {
        let mut cx = TestAppContext::single();
        let (sheet, _, cx) = open_sheet(&mut cx);

        cx.simulate_keystrokes("escape");

        assert!(!is_open(&sheet, cx));
    }
}
