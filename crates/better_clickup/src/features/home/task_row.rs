//! A Task as a row of a card of Home: the ring of its Status, its name over where it sits, a chip
//! about its Due date and its priority. It eases a fill in under the pointer, and opens the Task.

use clickup::AssignedTask;
use gpui_kit::component::v_flex;
use gpui_kit::{
    Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    Styled as _, div, px, rgb,
};

use crate::components::{HoverSurface, Pill, task_status_ring};
use crate::features::board::priority_mark;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The height of a row.
pub const ROW_HEIGHT: f32 = 56.;
const NAME_SIZE: f32 = 14.;
const NAME_LINE_HEIGHT: f32 = 18.;
const PLACE_LINE_HEIGHT: f32 = 16.;
/// How far the fill draws in under a press: the design scales a row to 0.99.
const PRESS_INSET: f32 = 0.005;
/// The width of the priority at the end of a row, the same with none so that the rows align.
const PRIORITY_WIDTH: f32 = 64.;

/// The row `id` of `task`, with `chip` then its priority at its end. The caller tells what a
/// click does.
pub fn task_row(id: impl Into<ElementId>, task: &AssignedTask, chip: Pill) -> HoverSurface {
    let name = div()
        .truncate()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(NAME_SIZE))
        .line_height(px(NAME_LINE_HEIGHT))
        .child(SharedString::from(task.name.clone()));
    let place = div()
        .mt(px(2.))
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .line_height(px(PLACE_LINE_HEIGHT))
        .text_color(rgb(colors().muted))
        .child(task_place(task));
    HoverSurface::new(id, px(RADIUS_CARD))
        .hover_fill(rgb(colors().background))
        .press_inset(PRESS_INSET)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(ROW_HEIGHT))
        .px(px(10.))
        .child(task_status_ring(&task.status))
        .child(v_flex().flex_1().min_w_0().child(name).child(place))
        .child(chip)
        .child(priority_slot(task))
}

/// The priority of `task` at the end of its row, or the room for one.
fn priority_slot(task: &AssignedTask) -> Div {
    let priority = task.priority.map(|priority| {
        priority_mark(priority).debug_selector(|| format!("home-priority-{}", task.id))
    });
    div().flex_none().w(px(PRIORITY_WIDTH)).children(priority)
}

/// Where `task` sits, after its custom Task id when it has one, and after its parent for a
/// Subtask whose parent is known: "↳ Ship 1.0 · NW-142 · Sprint 14".
fn task_place(task: &AssignedTask) -> SharedString {
    let place = match &task.custom_id {
        Some(custom_id) => format!("{custom_id} \u{b7} {}", task.list.name),
        None => task.list.name.clone(),
    };
    match parent_label(task) {
        Some(parent) => format!("{parent} \u{b7} {place}").into(),
        None => place.into(),
    }
}

/// The parent of `task`, as a Subtask names it under its own name: "↳ Ship 1.0". None for a
/// Task that is not a Subtask, or whose parent Home has not loaded.
pub fn parent_label(task: &AssignedTask) -> Option<SharedString> {
    let parent = task.parent_name.as_deref()?;
    Some(format!("\u{21b3} {parent}").into())
}
