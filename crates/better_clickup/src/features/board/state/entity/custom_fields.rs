//! The Custom Fields of a Task, which change like its other properties (see `editing.rs`): an
//! option picked, a box ticked, or a text, a number or an amount typed.

use clickup::CustomField;
use gpui_kit::Context;

use super::Board;
use crate::features::board::field_edit::{FieldChange, NotRead};
use crate::features::board::task_edit::TaskChange;

impl Board {
    /// The Custom Field `field_id` of the Task `task_id`, while the board has both.
    pub fn custom_field(&self, task_id: &str, field_id: &str) -> Option<&CustomField> {
        self.task(task_id)?
            .custom_fields
            .iter()
            .find(|field| field.id == field_id)
    }

    /// Picks the option `choice_id` of the dropdown `field_id` of the Task `task_id`, or clears
    /// it when it holds that option; gives the label `choice_id`, or takes it off.
    pub fn pick_field_choice(
        &mut self,
        task_id: &str,
        field_id: &str,
        choice_id: &str,
        cx: &mut Context<Self>,
    ) {
        let change = self
            .custom_field(task_id, field_id)
            .and_then(|field| FieldChange::pick(field, choice_id));
        self.set_field(task_id, change, cx);
    }

    /// Ticks the box of the Custom Field `field_id` of the Task `task_id`, or unticks it.
    pub fn toggle_field_checkbox(&mut self, task_id: &str, field_id: &str, cx: &mut Context<Self>) {
        let change = self
            .custom_field(task_id, field_id)
            .and_then(FieldChange::toggle);
        self.set_field(task_id, change, cx);
    }

    /// Sets the Custom Field `field_id` of the Task `task_id` to what `typed` reads as, or clears
    /// it when nothing is typed. Refuses a text that does not read, leaving the field as it is.
    pub fn type_field(
        &mut self,
        task_id: &str,
        field_id: &str,
        typed: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), NotRead> {
        let change = self
            .custom_field(task_id, field_id)
            .and_then(|field| FieldChange::typed(field, typed))
            .transpose()?;
        self.set_field(task_id, change, cx);
        Ok(())
    }

    fn set_field(&mut self, task_id: &str, change: Option<FieldChange>, cx: &mut Context<Self>) {
        if let Some(change) = change {
            self.edit_task(task_id, TaskChange::SetField(change), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, FieldChoice, FieldKind, FieldValue};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    fn choice(id: &str) -> FieldChoice {
        FieldChoice {
            id: id.to_owned(),
            name: id.to_uppercase(),
            color: None,
        }
    }

    /// A board of one Task, `a`, with an empty dropdown "env" of "local" and "prod", an empty
    /// checkbox "ok" and an empty number "size".
    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        let field = |id: &str, kind: FieldKind| CustomField {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
            value: None,
        };
        let mut a = task("a", "to do", 0.);
        a.custom_fields = vec![
            field(
                "env",
                FieldKind::Dropdown(vec![choice("local"), choice("prod")]),
            ),
            field("ok", FieldKind::Checkbox),
            field("size", FieldKind::Number),
        ];
        loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![a],
            },
        )
    }

    fn value(board: &Entity<Board>, field_id: &str, cx: &TestAppContext) -> Option<FieldValue> {
        board.read_with(cx, |board, _| {
            board
                .custom_field("a", field_id)
                .and_then(|field| field.value.clone())
        })
    }

    #[test]
    fn a_picked_option_shows_at_once() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.pick_field_choice("a", "env", "prod", cx);
        });

        assert_eq!(
            value(&board, "env", &cx),
            Some(FieldValue::Choices(vec![choice("prod")]))
        );
    }

    #[test]
    fn a_ticked_box_shows_at_once() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| {
            board.toggle_field_checkbox("a", "ok", cx);
        });

        assert_eq!(value(&board, "ok", &cx), Some(FieldValue::Checkbox(true)));
    }

    #[test]
    fn a_typed_text_that_does_not_read_leaves_the_field_as_it_is() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        let typed = board.update(&mut cx, |board, cx| {
            board.type_field("a", "size", "lots", cx)
        });

        assert_eq!((typed, value(&board, "size", &cx)), (Err(NotRead), None));
    }
}
