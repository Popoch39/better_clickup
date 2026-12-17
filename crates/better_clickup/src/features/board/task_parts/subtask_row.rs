//! How far the Subtasks of a Task are, as a bar and a count.

use clickup::SubtaskProgress;
use gpui_kit::component::h_flex;
use gpui_kit::{Div, FontWeight, ParentElement as _, Styled as _, div, px, rgb};

use crate::components::ProgressBar;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// How many Subtasks are done, as a bar and "done/total"; nothing for a Task without Subtasks.
pub fn subtask_row(subtasks: SubtaskProgress) -> Option<Div> {
    (subtasks.total > 0).then(|| {
        h_flex()
            .items_center()
            .gap(px(8.))
            .child(ProgressBar::new(subtasks.done, subtasks.total).flex_1())
            .child(
                div()
                    .flex_none()
                    .display_font()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(rgb(colors().text_secondary))
                    .child(format!("{}/{}", subtasks.done, subtasks.total)),
            )
    })
}
