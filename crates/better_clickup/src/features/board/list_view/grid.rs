//! The columns of the List view, which its titles and every row of a Task share: the check, the
//! name taking what is left, then the assignees, the due date, the priority and the actions.

use gpui_kit::component::h_flex;
use gpui_kit::{Div, Styled as _, div, px};

pub const CHECK_WIDTH: f32 = 24.;
pub const ASSIGNEES_WIDTH: f32 = 112.;
pub const DUE_WIDTH: f32 = 104.;
pub const PRIORITY_WIDTH: f32 = 56.;
pub const ACTIONS_WIDTH: f32 = 68.;
/// The space between two columns.
const COLUMN_GAP: f32 = 12.;
/// The space at each end of a row.
const ROW_PADDING: f32 = 12.;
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

/// The column of the name, which takes the width the others leave.
pub fn name_cell() -> Div {
    div().flex_1().min_w_0()
}
