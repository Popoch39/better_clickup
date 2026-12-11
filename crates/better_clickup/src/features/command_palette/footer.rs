//! The foot of the Command palette: what the keys do, and how many results show.

use gpui_kit::component::h_flex;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use crate::format::results_label;
use crate::theme::metrics::RADIUS_DRAWER;
use crate::theme::palette::{FOOTER, MUTED};
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The width of the edge of the panel, which the footer sits inside.
const PANEL_EDGE: f32 = 1.;

/// `count` is the number of results shown; none before a query is typed, when nothing was
/// searched.
pub(super) fn footer(count: Option<usize>) -> Div {
    h_flex()
        .flex_none()
        .gap(px(14.))
        .px(px(16.))
        .py(px(10.))
        // gpui clips to a rectangle: the tint follows the bottom corners of the panel itself.
        .rounded_b(px(RADIUS_DRAWER - PANEL_EDGE))
        .bg(rgb(FOOTER))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(MUTED))
        .child("\u{2191}\u{2193} Navigate")
        .child("\u{21b5} Open")
        .child(div().flex_1())
        .children(count.map(results_label))
}
