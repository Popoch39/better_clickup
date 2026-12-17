//! The dates of the Task the drawer or the sheet shows, as a chip that opens the date picker under
//! it: the start and the due date, the due date in the tone of its urgency. The new dates fade in.

use clickup::Task;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use super::labels::DatesLabel;
use super::menu::DatesMenu;
use crate::features::board::due_date::{DueTone, today};
use crate::features::board::state::Board;
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_detail::property_chip::{chevron, property_chip};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

const CALENDAR_ICON_SIZE: f32 = 14.;

#[derive(IntoElement)]
pub struct DatesPicker {
    target: EditTarget,
    label: DatesLabel,
}

impl DatesPicker {
    /// The dates of `task` of `board`, a Task that is `done` or not.
    pub fn new(board: &Entity<Board>, task: &Task, done: bool) -> Self {
        Self {
            target: EditTarget::task(board, &task.id),
            label: DatesLabel::of(task, done, today()),
        }
    }

    /// Sends the dates picked to `target` rather than to the Task of the board.
    pub fn editing(mut self, target: EditTarget) -> Self {
        self.target = target;
        self
    }
}

impl RenderOnce for DatesPicker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { target, label } = self;
        let value = fade_in(
            div().child(value(&label)),
            SharedString::from(format!("task-dates-{label:?}")),
        );
        let trigger = property_chip("task-dates-picker")
            .child(value)
            .child(chevron());
        DatesMenu::new("task-dates", target, trigger)
    }
}

/// The calendar and the dates, or that there are none.
fn value(label: &DatesLabel) -> AnyElement {
    let row = h_flex().items_center().gap(px(6.)).whitespace_nowrap();
    let icon = |color: u32| {
        Icon::new(IconName::Calendar)
            .size(px(CALENDAR_ICON_SIZE))
            .text_color(rgb(color))
    };
    match label {
        DatesLabel::None => row
            .text_color(rgb(colors().muted))
            .child(icon(colors().muted))
            .child("No dates"),
        DatesLabel::Start(start) => row
            .child(icon(colors().text_secondary))
            .child(SharedString::from(start.clone())),
        DatesLabel::Due { label, tone } => row.child(icon(tone_color(*tone))).child(
            div()
                .text_color(rgb(tone_color(*tone)))
                .child(SharedString::from(label.clone())),
        ),
        DatesLabel::Range { start, due, tone } => row
            .child(icon(tone_color(*tone)))
            .child(SharedString::from(start.clone()))
            .child(div().text_color(rgb(colors().muted)).child("\u{2192}"))
            .child(
                div()
                    .text_color(rgb(tone_color(*tone)))
                    .child(SharedString::from(due.clone())),
            ),
    }
    .into_any_element()
}

/// The colour a due date reads in on the chip: the text of its tone, ink when it is not pressing.
fn tone_color(tone: DueTone) -> u32 {
    match tone {
        DueTone::Overdue => colors().overdue_text,
        DueTone::Soon => colors().due_soon_text,
        DueTone::Neutral => colors().ink,
    }
}
