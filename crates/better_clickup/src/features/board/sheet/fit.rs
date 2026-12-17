//! Where the sheets stand in the window. The sheet of a Task fills the window but for a margin,
//! as ClickUp opens a Task; the sheet of a new Task stands a little under the top of the window.

use gpui_kit::{Pixels, Window, px};

/// The share of the height of the window left above the sheet of a new Task.
const TOP_SHARE: f32 = 0.08;
/// The space kept between a sheet and the edges of the window.
pub(in crate::features::board) const WINDOW_MARGIN: f32 = 24.;

/// How far below the top of `window` the sheet of a new Task stands.
pub(in crate::features::board) fn top(window: &Window) -> Pixels {
    let share = window.viewport_size().height * TOP_SHARE;
    if share < px(WINDOW_MARGIN) {
        px(WINDOW_MARGIN)
    } else {
        share
    }
}
