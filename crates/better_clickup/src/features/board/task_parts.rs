//! The pieces a Task shows on its card: its id and priority, its Subtask bar, its tags, due date
//! and assignees. Each piece renders on its own, so that other views of a Task can reuse it.

use clickup::{Priority, SubtaskProgress, User};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Div, FontWeight, Hsla, IntoElement, ParentElement as _, Rgba, SharedString,
    Styled as _, div, px, rgb,
};

use super::due_date::{DueDate, DueTone};
use crate::components::{AvatarStack, Pill, ProgressBar};
use crate::theme::palette::{
    BACKGROUND, DUE_SOON, DUE_SOON_TEXT, MUTED, OVERDUE, OVERDUE_TEXT, PRIORITY_HIGH, PRIORITY_LOW,
    PRIORITY_NORMAL, PRIORITY_URGENT, STATUS_FALLBACK, TEXT_SECONDARY, UNASSIGNED,
};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const PRIORITY_MARK_SIDE: f32 = 8.;
const STATUS_DOT_SIDE: f32 = 8.;
const AVATAR_SIDE: f32 = 24.;
/// How many assignees a card shows before it counts the others.
const MAX_AVATARS: usize = 3;
/// The dashed circle of a Task assigned to nobody, and its edge.
const UNASSIGNED_SIDE: f32 = 22.;
const UNASSIGNED_EDGE: f32 = 1.5;
const UNASSIGNED_ICON_SIZE: f32 = 12.;

/// The colour ClickUp gives a Status, such as `#3b5bdb`, or a neutral grey when it gives none
/// that reads.
pub(super) fn status_color(color: Option<&str>) -> Hsla {
    color
        .and_then(|color| Rgba::try_from(color).ok())
        .unwrap_or_else(|| rgb(STATUS_FALLBACK))
        .into()
}

/// The round mark of a Status, in its colour.
pub(super) fn status_dot(color: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(STATUS_DOT_SIDE))
        .rounded_full()
        .bg(color)
}

/// The custom id of the Task on the left, its priority on the right; nothing when it has
/// neither.
pub(super) fn id_row(custom_id: Option<SharedString>, priority: Option<Priority>) -> Option<Div> {
    if custom_id.is_none() && priority.is_none() {
        return None;
    }
    let row = h_flex()
        .items_center()
        .gap(px(8.))
        .when_some(custom_id, |row, custom_id| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .display_font()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(rgb(MUTED))
                    .child(custom_id),
            )
        })
        .child(div().flex_1())
        .when_some(priority, |row, priority| row.child(priority_mark(priority)));
    Some(row)
}

/// The coloured square of a priority and its name.
pub(super) fn priority_mark(priority: Priority) -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(TEXT_SECONDARY))
        .child(
            div()
                .flex_none()
                .size(px(PRIORITY_MARK_SIDE))
                .rounded(px(2.))
                .bg(rgb(priority_color(priority))),
        )
        .child(priority_label(priority))
}

fn priority_label(priority: Priority) -> &'static str {
    match priority {
        Priority::Urgent => "Urgent",
        Priority::High => "High",
        Priority::Normal => "Normal",
        Priority::Low => "Low",
    }
}

fn priority_color(priority: Priority) -> u32 {
    match priority {
        Priority::Urgent => PRIORITY_URGENT,
        Priority::High => PRIORITY_HIGH,
        Priority::Normal => PRIORITY_NORMAL,
        Priority::Low => PRIORITY_LOW,
    }
}

/// How many Subtasks are done, as a bar and "done/total"; nothing for a Task without Subtasks.
pub(super) fn subtask_row(subtasks: SubtaskProgress) -> Option<Div> {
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
                    .text_color(rgb(TEXT_SECONDARY))
                    .child(format!("{}/{}", subtasks.done, subtasks.total)),
            )
    })
}

/// The tags and the due date, wrapping when they do not fit, then the assignees at the right
/// end.
pub(super) fn meta_row(tags: &[SharedString], due: Option<&DueDate>, assignees: &[User]) -> Div {
    let labels = h_flex()
        .flex_1()
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .children(tags.iter().map(|tag| tag_pill(tag)))
        .children(due.map(due_pill));
    h_flex()
        .items_center()
        .gap(px(6.))
        .child(labels)
        .child(assignee_marks(assignees))
}

pub(super) fn tag_pill(name: &str) -> Pill {
    Pill::new(format!("#{name}"))
}

pub(super) fn due_pill(due: &DueDate) -> Pill {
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

/// The first assignees and how many more, or a dashed circle when nobody is assigned.
fn assignee_marks(assignees: &[User]) -> AnyElement {
    if assignees.is_empty() {
        unassigned_mark().into_any_element()
    } else {
        AvatarStack::new(assignees, px(AVATAR_SIDE))
            .limit(MAX_AVATARS)
            .into_any_element()
    }
}

/// An empty seat: a person on a dashed circle.
fn unassigned_mark() -> Div {
    let side = UNASSIGNED_SIDE + UNASSIGNED_EDGE * 2.;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        // Dashes only draw well on a radius of exactly half the side.
        .rounded(px(side / 2.))
        .border(px(UNASSIGNED_EDGE))
        .border_dashed()
        .border_color(rgb(UNASSIGNED))
        .text_color(rgb(MUTED))
        .child(Icon::new(IconName::User).size(px(UNASSIGNED_ICON_SIZE)))
}
