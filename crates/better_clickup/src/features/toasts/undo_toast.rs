//! The Undo toast of a Task taken off its List: a dark pill that names the Task and what was
//! done to it, with an Undo button that brings it back and a close button.

use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use super::error_toast::{CLOSE_ICON_SIZE, CLOSE_SIDE};
use super::pill::{ToastFrame, toast_pill};
use super::state::{BulkChange, BulkChangeKind, StatusChange, TaskRemoval, ToastId, Toasts};
use crate::components::{Button, ButtonKind, CloseButton};
use crate::features::board::{Removal, priority_label};
use crate::format::status_label;
use crate::theme::palette::colors;

const UNDO_HEIGHT: f32 = 28.;
/// Names the Undo toast `id` for the tests.
pub(super) fn undo_toast_selector(id: ToastId) -> String {
    format!("undo-toast-{}", id.number())
}

/// Names the Undo button of the Undo toast `id` for the tests.
pub(super) fn undo_button_selector(id: ToastId) -> String {
    format!("undo-toast-undo-{}", id.number())
}

/// What an Undo toast says: the name of the Task, cut short when long, then what was done to it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct UndoText {
    pub(super) name: SharedString,
    pub(super) done: SharedString,
}

/// What the Undo toast of `removal` says: "“Fix login” archived" for one Task, "3 tasks
/// deleted" for several.
pub(super) fn removal_text(removal: &TaskRemoval) -> UndoText {
    let done = match removal.removal() {
        Removal::Archive => "archived",
        Removal::Delete => "deleted",
    };
    match removal.tasks() {
        [task] => UndoText {
            name: format!("\u{201c}{}", task.name).into(),
            done: format!("\u{201d} {done}").into(),
        },
        tasks => UndoText {
            name: format!("{} tasks", tasks.len()).into(),
            done: format!(" {done}").into(),
        },
    }
}

/// What the Undo toast of `change` says: "“Fix login” moved to Done".
pub(super) fn status_change_text(change: &StatusChange) -> UndoText {
    UndoText {
        name: format!("\u{201c}{}", change.task_name()).into(),
        done: format!("\u{201d} moved to {}", status_label(change.after())).into(),
    }
}

/// What the Undo toast of `change` says, with how many Tasks it changed: "3 tasks moved to
/// Done", "Ada assigned to 3 tasks", "Dates changed on 3 tasks".
pub(super) fn bulk_change_text(change: &BulkChange) -> UndoText {
    let tasks = match change.count() {
        1 => "1 task".to_owned(),
        count => format!("{count} tasks"),
    };
    let (name, done) = match change.kind() {
        BulkChangeKind::Status(status) => (tasks, format!(" moved to {}", status_label(status))),
        BulkChangeKind::Priority(Some(priority)) => (
            tasks,
            format!(" set to {} priority", priority_label(*priority)),
        ),
        BulkChangeKind::Priority(None) => ("Priority cleared".to_owned(), format!(" on {tasks}")),
        BulkChangeKind::Dates => ("Dates changed".to_owned(), format!(" on {tasks}")),
        BulkChangeKind::Assignee { name, assigned } => {
            let done = if *assigned {
                "assigned to"
            } else {
                "unassigned from"
            };
            (name.clone(), format!(" {done} {tasks}"))
        }
        BulkChangeKind::Tag { name, added } => {
            let done = if *added { "added to" } else { "removed from" };
            (
                format!("\u{201c}{name}"),
                format!("\u{201d} {done} {tasks}"),
            )
        }
    };
    UndoText {
        name: name.into(),
        done: done.into(),
    }
}

/// What the Undo toast of the deletion of a Comment says.
pub(super) fn comment_deletion_text() -> UndoText {
    UndoText {
        name: "Comment".into(),
        done: " deleted".into(),
    }
}

#[derive(IntoElement)]
pub(super) struct UndoToast {
    id: ToastId,
    text: UndoText,
    toasts: Entity<Toasts>,
    frame: ToastFrame,
}

impl UndoToast {
    /// The Undo toast `id` of `toasts`, telling `text`, drawn as `frame` has it.
    pub(super) fn new(
        id: ToastId,
        text: UndoText,
        toasts: &Entity<Toasts>,
        frame: ToastFrame,
    ) -> Self {
        Self {
            id,
            text,
            toasts: toasts.clone(),
            frame,
        }
    }

    fn undo_button(&self) -> impl IntoElement {
        let (id, toasts) = (self.id, self.toasts.clone());
        let button = Button::new(("toast-undo", id.number()), ButtonKind::OnInk, "Undo")
            .hug()
            .height(UNDO_HEIGHT)
            .on_click(move |_, _, cx| toasts.update(cx, |toasts, cx| toasts.undo(id, cx)));
        div()
            .flex_none()
            .debug_selector(move || undo_button_selector(id))
            .child(button)
    }

    fn close_button(&self) -> CloseButton {
        let (id, toasts) = (self.id, self.toasts.clone());
        CloseButton::new(
            ("toast-close", id.number()),
            px(CLOSE_SIDE),
            px(CLOSE_ICON_SIZE),
        )
        .foreground(rgb(colors().on_ink_muted))
        .on_click(move |_, _, cx| toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx)))
    }
}

impl RenderOnce for UndoToast {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let id = self.id;
        let row = h_flex()
            .gap(px(6.))
            .debug_selector(move || undo_toast_selector(id))
            .child(text(&self.text))
            .child(self.undo_button())
            .child(self.close_button());
        toast_pill(row, self.frame)
    }
}

/// The name of the Task, cut short to leave room for what was done to it.
fn text(text: &UndoText) -> impl IntoElement {
    h_flex()
        .flex_1()
        .min_w_0()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().on_ink_panel))
        .child(div().min_w_0().truncate().child(text.name.clone()))
        .child(div().flex_none().child(text.done.clone()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use clickup::Client;

    use super::*;
    use crate::features::board::fixtures::task;
    use crate::features::toasts::{BulkEdit, BulkValue, StatusMove};
    use clickup::Priority;

    /// The `removal` of Tasks named `names`.
    fn removal_of(removal: Removal, names: &[&str]) -> TaskRemoval {
        let client = Client::with_personal_api_token("pk_test", None).expect("the client builds");
        let tasks = names
            .iter()
            .map(|name| clickup::Task {
                id: (*name).to_owned(),
                name: (*name).to_owned(),
                ..task("a", "to do", 1.)
            })
            .collect();
        TaskRemoval::new(removal, "900", tasks, Arc::new(client))
    }

    fn told(removal: &TaskRemoval) -> String {
        let text = removal_text(removal);
        format!("{}{}", text.name, text.done)
    }

    #[test]
    fn an_archive_is_told_with_the_name_of_its_task() {
        let archive = removal_of(Removal::Archive, &["Fix login"]);

        assert_eq!(told(&archive), "\u{201c}Fix login\u{201d} archived");
    }

    #[test]
    fn the_deletion_of_one_task_is_told_with_its_name() {
        let deletion = removal_of(Removal::Delete, &["Fix login"]);

        assert_eq!(told(&deletion), "\u{201c}Fix login\u{201d} deleted");
    }

    #[test]
    fn the_deletion_of_several_tasks_is_told_with_their_count() {
        let deletion = removal_of(Removal::Delete, &["Fix login", "Ship", "Test"]);

        assert_eq!(told(&deletion), "3 tasks deleted");
    }

    /// What the Undo toast of `kind`, made to `count` Tasks, says.
    fn told_bulk(kind: BulkChangeKind, count: usize) -> String {
        let client = Client::with_personal_api_token("pk_test", None).expect("the client builds");
        let status = || BulkValue::Status("to do".to_owned());
        let edits = (0..count)
            .map(|n| BulkEdit::new(&n.to_string(), status(), status()))
            .collect();
        let text = bulk_change_text(&BulkChange::new("900", kind, edits, Arc::new(client)));
        format!("{}{}", text.name, text.done)
    }

    #[test]
    fn a_bulk_move_is_told_with_its_count_and_its_new_status() {
        let told = told_bulk(BulkChangeKind::Status("done".to_owned()), 3);

        assert_eq!(told, "3 tasks moved to Done");
    }

    #[test]
    fn a_bulk_priority_is_told_with_its_count_and_the_priority() {
        let told = told_bulk(BulkChangeKind::Priority(Some(Priority::Urgent)), 2);

        assert_eq!(told, "2 tasks set to Urgent priority");
    }

    #[test]
    fn a_bulk_change_of_one_task_counts_it_alone() {
        let told = told_bulk(BulkChangeKind::Dates, 1);

        assert_eq!(told, "Dates changed on 1 task");
    }

    #[test]
    fn a_bulk_assignment_is_told_with_the_name_of_whom_it_assigned() {
        let kind = BulkChangeKind::Assignee {
            name: "Ada".to_owned(),
            assigned: false,
        };

        assert_eq!(told_bulk(kind, 4), "Ada unassigned from 4 tasks");
    }

    #[test]
    fn a_bulk_tag_is_told_with_the_name_of_the_tag() {
        let kind = BulkChangeKind::Tag {
            name: "bug".to_owned(),
            added: true,
        };

        assert_eq!(told_bulk(kind, 2), "\u{201c}bug\u{201d} added to 2 tasks");
    }

    #[test]
    fn a_move_is_told_with_the_name_of_its_task_and_its_new_status() {
        let client = Client::with_personal_api_token("pk_test", None).expect("the client builds");
        let moved = StatusMove {
            task_id: "a",
            task_name: "Fix login",
            before: "to do",
            after: "done",
        };
        let change = StatusChange::new("900", moved, Arc::new(client));

        let text = status_change_text(&change);

        let told = format!("{}{}", text.name, text.done);
        assert_eq!(told, "\u{201c}Fix login\u{201d} moved to Done");
    }

    #[test]
    fn the_deletion_of_a_comment_is_told_as_such() {
        let text = comment_deletion_text();

        assert_eq!(format!("{}{}", text.name, text.done), "Comment deleted");
    }
}
