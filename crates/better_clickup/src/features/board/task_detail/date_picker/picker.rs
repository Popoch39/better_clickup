//! The dates of the Task the drawer or the sheet shows, as a chip that opens the date picker under
//! it: the start and the due date, the due date in the tone of its urgency. The new dates fade in.

use clickup::Task;
use gpui_kit::assets::IconName;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use super::labels::DatesLabel;
use super::panel::DatesPanel;
use crate::features::board::due_date::{DueTone, today};
use crate::features::board::state::Board;
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_detail::popover_surface::sized_panel;
use crate::features::board::task_detail::property_chip::{chevron, property_chip};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

const CALENDAR_ICON_SIZE: f32 = 14.;
/// The gap between the chip and the picker under it.
const POPOVER_OFFSET: f32 = 6.;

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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { target, label } = self;
        // Kept while the chip shows, so that the picker keeps its month and its place between
        // two renders.
        let panel = window.use_keyed_state("task-dates-panel", cx, |_, cx| DatesPanel::new(cx));
        let (open, focus_handle) = {
            let panel = panel.read(cx);
            (panel.is_open(), panel.focus_handle().clone())
        };
        let value = fade_in(
            div().child(value(&label)),
            SharedString::from(format!("task-dates-{label:?}")),
        );
        let trigger = property_chip("task-dates-picker")
            .child(value)
            .child(chevron());
        let toggled = panel.clone();
        Popover::new("task-dates-popover")
            .appearance(false)
            .offset(px(POPOVER_OFFSET))
            .open(open)
            .track_focus(&focus_handle)
            .on_open_change(move |open, _, cx| {
                toggled.update(cx, |panel, cx| {
                    if *open {
                        panel.open(target.clone(), cx);
                    } else {
                        panel.close(cx);
                    }
                });
            })
            .trigger(trigger)
            .content(move |_, _, _| sized_panel(&panel, DatesPanel::layout()))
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
