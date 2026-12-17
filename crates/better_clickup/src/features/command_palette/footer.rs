//! The foot of the Command palette: what the keys do, and how many results show, or where the
//! Task index stands while it is not complete.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, Div, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgb,
};

use super::task_index::IndexState;
use super::task_indexer::TaskIndexer;
use crate::components::HoverSurface;
use crate::format::{indexing_label, results_label};
use crate::theme::metrics::{RADIUS_DRAWER, RADIUS_ROW};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The width of the edge of the panel, which the footer sits inside.
const PANEL_EDGE: f32 = 1.;
const PARTIAL_NOTE: &str = "Partial index: older Tasks may be missing";
const FAILURE_NOTE: &str = "Tasks could not all be loaded";
const SIGN_SIZE: f32 = 14.;
const RETRY_HEIGHT: f32 = 22.;
/// How far the Retry button reaches past the line of text, above and below, so that the footer
/// keeps its height whatever the index says.
const RETRY_OVERHANG: f32 = 3.;

/// `count` is the number of results shown; none before a query is typed, when nothing was
/// searched. While the index loads, how far it is stands in place of the count.
pub(super) fn footer(
    count: Option<usize>,
    index: IndexState,
    task_indexer: &Entity<TaskIndexer>,
) -> Div {
    let count = count.filter(|_| !matches!(index, IndexState::Loading { .. }));
    h_flex()
        .flex_none()
        .gap(px(14.))
        .px(px(16.))
        .py(px(10.))
        // gpui clips to a rectangle: the tint follows the bottom corners of the panel itself.
        .rounded_b(px(RADIUS_DRAWER - PANEL_EDGE))
        .bg(rgb(colors().footer))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child("\u{2191}\u{2193} Navigate")
        .child("\u{21b5} Open")
        .child(div().flex_1())
        .children(index_note(index, task_indexer))
        .children(count.map(results_label))
}

/// What the footer says of the index, faded in as it changes; nothing once it is complete.
fn index_note(index: IndexState, task_indexer: &Entity<TaskIndexer>) -> Option<AnyElement> {
    let (id, note) = match index {
        IndexState::Loading { tasks } => ("index-loading", div().child(indexing_label(tasks))),
        IndexState::Partial => ("index-partial", div().child(PARTIAL_NOTE)),
        IndexState::Failed => ("index-failed", failure_note(task_indexer)),
        IndexState::Complete => return None,
    };
    Some(fade_in(note, id).into_any_element())
}

/// A warning that the walk stopped on a failure, and a way to carry it on.
fn failure_note(task_indexer: &Entity<TaskIndexer>) -> Div {
    let task_indexer = task_indexer.clone();
    let sign = Icon::new(IconName::TriangleAlert)
        .size(px(SIGN_SIZE))
        .text_color(rgb(colors().danger));
    let retry = HoverSurface::new("index-retry", px(RADIUS_ROW))
        .foreground(rgb(colors().text_strong))
        .flex()
        .items_center()
        .h(px(RETRY_HEIGHT))
        .my(px(-RETRY_OVERHANG))
        .px(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| task_indexer.update(cx, TaskIndexer::retry))
        .child("Retry");
    h_flex()
        .gap(px(6.))
        .child(sign)
        .child(FAILURE_NOTE)
        .child(retry)
}
