//! The changes of the bulk bar, each a button on its ink: the menus of a Task, opening above the
//! bar on all the checked Tasks at once, and the deletion of them all.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    Anchor, AnyElement, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, div, px, rgb,
};

use crate::components::HoverSurface;
use crate::features::board::state::Board;
use crate::features::board::task_detail::{
    AssigneeMenu, DatesMenu, EditTarget, PriorityMenu, StatusMenu, TagMenu,
};
use crate::theme::palette::colors;

/// The height of an entry of the bar, as the dock's.
pub const BAR_HEIGHT: f32 = 40.;
const ICON_SIZE: f32 = 15.;
const BUTTON_PADDING: f32 = 12.;
const HOVER_OPACITY: f32 = 0.1;
const DANGER_HOVER_OPACITY: f32 = 0.22;
/// The thin rule before the deletion, as the dock's before the call to create a Task.
const RULE_HEIGHT: f32 = 24.;
const RULE_MARGIN: f32 = 6.;
const RULE_OPACITY: f32 = 0.16;
/// Names the button that deletes the checked Tasks.
pub const BULK_DELETE_SELECTOR: &str = "bulk-delete-button";
/// The menus open above the bar, their bottom left corner over the button.
const MENU_ANCHOR: Anchor = Anchor::BottomLeft;

/// The buttons of the bar, which change the Tasks `task_ids` of `board`.
pub fn actions(board: &Entity<Board>, task_ids: &Rc<[String]>) -> Vec<AnyElement> {
    let target = EditTarget::tasks(board, task_ids.clone());
    vec![
        StatusMenu::for_tasks(
            "bulk-status",
            board,
            task_ids.clone(),
            button("bulk-status-button", IconName::CircleDot, "Status"),
        )
        .anchor(MENU_ANCHOR)
        .into_any_element(),
        AssigneeMenu::new(
            "bulk-assignees",
            board,
            target.clone(),
            button("bulk-assignees-button", IconName::Users, "Assignees"),
        )
        .anchor(MENU_ANCHOR)
        .into_any_element(),
        DatesMenu::new(
            "bulk-dates",
            target.clone(),
            button("bulk-dates-button", IconName::Calendar, "Dates"),
        )
        .anchor(MENU_ANCHOR)
        .into_any_element(),
        PriorityMenu::new(
            "bulk-priority",
            target,
            button("bulk-priority-button", IconName::Flag, "Priority"),
        )
        .anchor(MENU_ANCHOR)
        .into_any_element(),
        TagMenu::for_tasks(
            "bulk-tags",
            board,
            task_ids.clone(),
            button("bulk-tags-button", IconName::Tag, "Tags"),
        )
        .anchor(MENU_ANCHOR)
        .into_any_element(),
        rule().into_any_element(),
        delete_button(board, task_ids).into_any_element(),
    ]
}

/// A button of the bar, `icon` before `label`, light on its ink and lit under the pointer and
/// while its menu is open.
fn button(id: &'static str, icon: IconName, label: &'static str) -> HoverSurface {
    let on_ink: Hsla = rgb(colors().on_ink_panel).into();
    HoverSurface::new(id, px(BAR_HEIGHT / 2.))
        .foreground(on_ink)
        .hover_fill(on_ink.opacity(HOVER_OPACITY))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(7.))
        .h(px(BAR_HEIGHT))
        .px(px(BUTTON_PADDING))
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(icon).size(px(ICON_SIZE)))
        .child(label)
}

/// The button that deletes the Tasks: they leave the List at once, under one Undo toast.
fn delete_button(board: &Entity<Board>, task_ids: &Rc<[String]>) -> HoverSurface {
    let danger: Hsla = rgb(colors().danger).into();
    let (board, task_ids) = (board.clone(), task_ids.clone());
    button(BULK_DELETE_SELECTOR, IconName::Trash, "Delete")
        .debug_selector(|| BULK_DELETE_SELECTOR.to_owned())
        .hover_fill(danger.opacity(DANGER_HOVER_OPACITY))
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.delete_tasks(&task_ids, cx));
        })
}

/// The thin rule before the deletion.
fn rule() -> impl IntoElement {
    let color: Hsla = rgb(colors().on_ink_panel).into();
    h_flex().flex_none().mx(px(RULE_MARGIN)).child(
        div()
            .w(px(1.))
            .h(px(RULE_HEIGHT))
            .bg(color.opacity(RULE_OPACITY)),
    )
}
