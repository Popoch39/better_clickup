//! The columns of the List view, which its titles and every row of a Task share: the check, the
//! name as wide as ClickUp draws it, then the columns of the List view, each on its width.

use gpui_kit::component::h_flex;
use gpui_kit::{Div, Styled as _, div, px};

use super::columns::NAME_MIN_WIDTH;

pub const CHECK_WIDTH: f32 = 24.;
/// The space between two columns.
const COLUMN_GAP: f32 = 12.;
/// The space at each end of a row.
pub const ROW_PADDING: f32 = 12.;
/// How far the rows sit in from the edges of their panel.
pub const ROWS_INSET: f32 = 8.;
/// A row of a Task, its divider included.
pub const ROW_HEIGHT: f32 = 36.;
/// The header of a group, which leaves room above it.
pub const GROUP_HEIGHT: f32 = 40.;

/// A row laid out on the columns of the List view. The list lays its items out at the width of
/// their content, so a row of the list sets `w_full` itself to line its columns up with the
/// titles.
pub fn grid_row() -> Div {
    h_flex()
        .items_center()
        .gap(px(COLUMN_GAP))
        .px(px(ROW_PADDING))
}

/// A column of fixed `width`.
pub fn cell(width: f32) -> Div {
    div().flex_none().w(px(width))
}

/// The column of the name, `width` wide, which gives up room down to a floor when the panel is
/// too narrow for every column.
pub fn name_cell(width: f32) -> Div {
    div().flex_shrink(1.).w(px(width)).min_w(px(NAME_MIN_WIDTH))
}
