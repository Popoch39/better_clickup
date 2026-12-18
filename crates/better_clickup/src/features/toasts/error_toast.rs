//! A toast that tells an error: why ClickUp refused to create a Task, a move or another change
//! of a Task or of its Comments, or that a Task asked for is no longer in the List. A dark pill
//! with a warning sign, the title and the message under it, and a close button.

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use super::state::{ToastId, Toasts};
use crate::components::{CloseButton, WarningRow};
use crate::features::board::{Notice, Removal};
use crate::format::{
    archive_failure_message, change_failure_message, comment_delete_failure_message,
    comment_post_failure_message, create_failure_message, delete_failure_message,
    move_failure_message,
};
use crate::theme::metrics::lifted_shadow;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The width of a toast once in place, as the Spatial design has it.
pub(super) const WIDTH: f32 = 320.;
/// How much narrower a toast starts as it comes in: gpui has no transform, so the pill grows
/// from 0.96 of its width in place of a scale.
const START_SCALE: f32 = 0.96;
/// How far below its place a toast starts as it rises in, in logical pixels.
const RISE: f32 = 8.;
const CLOSE_SIDE: f32 = 28.;
const CLOSE_ICON_SIZE: f32 = 14.;
/// Names an error toast for the tests.
pub(super) const TOAST_SELECTOR: &str = "error-toast";

/// What a toast says: its title, then a message under it when it has one.
#[derive(Clone)]
pub(super) struct ToastText {
    pub(super) title: SharedString,
    pub(super) message: Option<SharedString>,
}

#[derive(IntoElement)]
pub(super) struct ErrorToast {
    id: ToastId,
    text: ToastText,
    toasts: Entity<Toasts>,
    /// How far the toast is in, from 0 to 1.
    presence: f32,
}

impl ErrorToast {
    /// The toast `id` of `toasts`, telling `text`, in place once `presence` is 1.
    pub(super) fn new(
        id: ToastId,
        text: ToastText,
        toasts: &Entity<Toasts>,
        presence: f32,
    ) -> Self {
        Self {
            id,
            text,
            toasts: toasts.clone(),
            presence,
        }
    }
}

impl RenderOnce for ErrorToast {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (id, toasts, presence) = (self.id, self.toasts, self.presence);
        let close = CloseButton::new(
            ("toast-close", id.number()),
            px(CLOSE_SIDE),
            px(CLOSE_ICON_SIZE),
        )
        .foreground(rgb(colors().on_ink_muted))
        .on_click(move |_, _, cx| toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx)));
        let scale = START_SCALE + (1. - START_SCALE) * presence;
        WarningRow::new(text(self.text))
            .action(close)
            .debug_selector(|| TOAST_SELECTOR.to_owned())
            .relative()
            .top(px(RISE * (1. - presence)))
            .opacity(presence)
            .w(px(WIDTH * scale))
            .py(px(12.))
            .pl(px(18.))
            .pr(px(10.))
            .rounded_full()
            .bg(rgb(colors().ink_panel))
            .shadow(lifted_shadow(1.))
            // The view under the toast takes no pointer through it.
            .occlude()
    }
}

/// The title of a toast over its message, in the colours laid on ink.
fn text(text: ToastText) -> gpui_kit::Div {
    v_flex()
        .gap(px(2.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors().on_ink_panel))
                .truncate()
                .child(text.title),
        )
        .children(text.message.map(|message| {
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().on_ink_muted))
                .child(message)
        }))
}

/// What `notice` says.
pub(super) fn notice_text(notice: &Notice) -> ToastText {
    let (title, message): (SharedString, Option<SharedString>) = match notice {
        Notice::MoveRefused { task_name, error } => (
            format!("Could not move \u{201c}{task_name}\u{201d}").into(),
            Some(move_failure_message(error)),
        ),
        Notice::ChangeRefused { task_name, error } => (
            format!("Could not change \u{201c}{task_name}\u{201d}").into(),
            Some(change_failure_message(error)),
        ),
        Notice::TaskNotCreated { task_name, error } => (
            format!("Could not create \u{201c}{task_name}\u{201d}").into(),
            Some(create_failure_message(error)),
        ),
        Notice::TaskNotRemoved {
            task_name,
            removal: Removal::Archive,
            error,
        } => (
            format!("Could not archive \u{201c}{task_name}\u{201d}").into(),
            Some(archive_failure_message(error)),
        ),
        Notice::TaskNotRemoved {
            task_name,
            removal: Removal::Delete,
            error,
        } => (
            format!("Could not delete \u{201c}{task_name}\u{201d}").into(),
            Some(delete_failure_message(error)),
        ),
        Notice::CommentNotPosted { error } => (
            "Your Comment was not posted".into(),
            Some(comment_post_failure_message(error)),
        ),
        Notice::CommentNotDeleted { error } => (
            "The Comment was not deleted".into(),
            Some(comment_delete_failure_message(error)),
        ),
        Notice::TaskGone { list_name } => (
            format!("This Task is no longer in {list_name}").into(),
            None,
        ),
    };
    ToastText { title, message }
}

#[cfg(test)]
mod tests {
    use clickup::Error;

    use super::notice_text;
    use crate::features::board::Notice;

    #[test]
    fn a_task_gone_is_told_with_the_name_of_its_list_and_no_message() {
        let notice = Notice::TaskGone {
            list_name: "Sprint 14".to_owned(),
        };

        let text = notice_text(&notice);

        assert_eq!(text.title.as_ref(), "This Task is no longer in Sprint 14");
        assert_eq!(text.message, None);
    }

    #[test]
    fn a_refused_move_is_told_with_the_name_of_its_task_and_why() {
        let notice = Notice::MoveRefused {
            task_name: "Fix login".to_owned(),
            error: Error::Unauthorized,
        };

        let text = notice_text(&notice);

        assert_eq!(
            text.title.as_ref(),
            "Could not move \u{201c}Fix login\u{201d}"
        );
        assert_eq!(
            text.message.as_deref(),
            Some("ClickUp denied moving this Task.")
        );
    }
}
