//! The pieces the tiles share: the mark of a List, the chip of how far it is, the colours of the
//! groups of Statuses, and the way into the Board view that the pointer reveals.

use clickup::User;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

use super::super::digest::{ListDigest, ListPhase, StatusGroup};
use crate::components::{Avatar, Pill};
use crate::theme::palette::{
    AVATAR_FALLBACK, AVATAR_FALLBACK_TEXT, BACKGROUND, DUE_SOON, DUE_SOON_TEXT, GROUP_DONE,
    GROUP_IN_PROGRESS, GROUP_TO_DO, INFO_TEXT, INFO_TINT, OVERDUE, OVERDUE_TEXT, STATUS_FALLBACK,
    SUCCESS_TEXT, SUCCESS_TINT, TEXT_SECONDARY, UNASSIGNED,
};

/// How far left of its place the way into the Board view starts as it is revealed.
const REVEAL_SHIFT: f32 = 6.;
const CHIP_TEXT_SIZE: f32 = 11.;
const MARK_ICON_SIZE: f32 = 14.;

/// The colour of a group of Statuses: its bar and its dots.
pub fn group_color(group: StatusGroup) -> u32 {
    match group {
        StatusGroup::ToDo => GROUP_TO_DO,
        StatusGroup::InProgress => GROUP_IN_PROGRESS,
        StatusGroup::Done => GROUP_DONE,
    }
}

/// The dot before the name of a group, a step darker than its bar for To do.
pub fn group_dot_color(group: StatusGroup) -> u32 {
    match group {
        StatusGroup::ToDo => STATUS_FALLBACK,
        StatusGroup::InProgress | StatusGroup::Done => group_color(group),
    }
}

/// The tint of the mark of a List and its ink: red while a Task is overdue, else by how far the
/// List is.
fn mark_colors(digest: Option<&ListDigest>) -> (u32, u32) {
    let Some(digest) = digest else {
        return (BACKGROUND, TEXT_SECONDARY);
    };
    if digest.overdue() > 0 {
        return (OVERDUE, OVERDUE_TEXT);
    }
    match digest.phase() {
        ListPhase::Empty => (BACKGROUND, TEXT_SECONDARY),
        ListPhase::NotStarted => (INFO_TINT, INFO_TEXT),
        ListPhase::InProgress => (AVATAR_FALLBACK, AVATAR_FALLBACK_TEXT),
        ListPhase::Done => (SUCCESS_TINT, SUCCESS_TEXT),
    }
}

/// The mark of a List, `side` wide: a board in a rounded square, tinted as the List stands.
pub fn list_mark(side: f32, digest: Option<&ListDigest>) -> Div {
    let (tint, ink) = mark_colors(digest);
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(side * 0.3))
        .bg(rgb(tint))
        .text_color(rgb(ink))
        .child(Icon::new(IconName::SquareKanban).size(px(MARK_ICON_SIZE)))
}

/// The chip of how far the List is.
pub fn phase_chip(phase: ListPhase) -> Pill {
    let (label, tint, ink) = match phase {
        ListPhase::Empty => ("No Tasks", BACKGROUND, TEXT_SECONDARY),
        ListPhase::NotStarted => ("Not started", INFO_TINT, INFO_TEXT),
        ListPhase::InProgress => ("In progress", DUE_SOON, DUE_SOON_TEXT),
        ListPhase::Done => ("Done", SUCCESS_TINT, SUCCESS_TEXT),
    };
    Pill::new(label)
        .text_size(px(CHIP_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .bg(rgb(tint))
        .text_color(rgb(ink))
}

/// `element` shown as far as `reveal` says, sliding the last few pixels into its place.
pub fn revealed(element: Div, reveal: f32) -> Div {
    element
        .relative()
        .left(px(-REVEAL_SHIFT * (1. - reveal)))
        .opacity(reveal)
}

/// The avatar of who a Task is assigned to, `side` wide, or an empty dashed seat.
pub fn assignee_mark(assignee: Option<&User>, side: f32) -> impl IntoElement {
    match assignee {
        Some(user) => Avatar::for_user(user, px(side)).into_any_element(),
        None => div()
            .flex_none()
            .size(px(side))
            .rounded(px(side / 2.))
            .border(px(1.5))
            .border_dashed()
            .border_color(rgb(UNASSIGNED))
            .into_any_element(),
    }
}
