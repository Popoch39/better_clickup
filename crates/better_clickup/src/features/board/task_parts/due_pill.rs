//! The due date of a Task, as a pill in the tone of its urgency.

use gpui_kit::{FontWeight, Styled as _, rgb};

use crate::components::Pill;
use crate::features::board::due_date::{DueDate, DueTone};
use crate::theme::palette::{
    BACKGROUND, DUE_SOON, DUE_SOON_TEXT, OVERDUE, OVERDUE_TEXT, TEXT_SECONDARY,
};

pub fn due_pill(due: &DueDate) -> Pill {
    let (background, text) = match due.tone {
        DueTone::Overdue => (OVERDUE, OVERDUE_TEXT),
        DueTone::Soon => (DUE_SOON, DUE_SOON_TEXT),
        DueTone::Neutral => (BACKGROUND, TEXT_SECONDARY),
    };
    Pill::new(due.label.clone())
        .bg(rgb(background))
        .text_color(rgb(text))
        .font_weight(FontWeight::MEDIUM)
}
