//! The sections under the properties of the sheet: the description and the Subtasks on the
//! left, the Comments on the right, each under a small title.

use clickup::SubtaskProgress;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, Div, Entity, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, relative,
    rgb,
};

use crate::components::ProgressBar;
use crate::features::board::state::Board;
use crate::features::board::task_detail::{CommentComposer, comment_list};
use crate::theme::palette::{MUTED, TEXT_STRONG};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const DESCRIPTION_SIZE: f32 = 14.;
const DESCRIPTION_LINE_HEIGHT: f32 = 1.6;
const SUBTASK_BAR_WIDTH: f32 = 64.;

/// The small title over a section.
fn heading(title: &'static str) -> Div {
    div()
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(MUTED))
        .child(title)
}

/// The description of the Task as plain text, or that it has none.
pub(super) fn description_section(text: Option<SharedString>) -> Div {
    let paragraph = div()
        .text_size(px(DESCRIPTION_SIZE))
        .line_height(relative(DESCRIPTION_LINE_HEIGHT));
    let paragraph = match text {
        Some(text) => paragraph.text_color(rgb(TEXT_STRONG)).child(text),
        None => paragraph.text_color(rgb(MUTED)).child("No description"),
    };
    v_flex()
        .gap(px(10.))
        .child(heading("Description"))
        .child(paragraph)
}

/// How many Subtasks are done, as a bar and in numbers; nothing for a Task without any.
pub(super) fn subtasks_section(subtasks: SubtaskProgress) -> Option<Div> {
    if subtasks.total == 0 {
        return None;
    }
    let count = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(format!("{} of {}", subtasks.done, subtasks.total));
    let row = h_flex()
        .items_center()
        .gap(px(10.))
        .child(heading("Subtasks").flex_1())
        .child(ProgressBar::new(subtasks.done, subtasks.total).w(px(SUBTASK_BAR_WIDTH)))
        .child(count);
    Some(row)
}

/// The Comments of the Task, as far as they are loaded, and the composer to add one.
pub(super) fn activity_section(
    board: &Entity<Board>,
    composer: &Entity<CommentComposer>,
    cx: &App,
) -> Div {
    v_flex()
        .gap(px(14.))
        .child(heading("Activity"))
        .child(comment_list(board, cx))
        .child(composer.clone())
}
