//! Stands where the rows of the List view will, laid out like them, while the board loads.

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Div, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, px, relative,
};

use super::columns::ColumnLayout;
use super::grid::{
    CHECK_WIDTH, GROUP_HEIGHT, ROW_HEIGHT, ROWS_INSET, SELECT_WIDTH, cell, column_cell, grid_row,
    name_cell,
};
use crate::components::Skeleton;

/// How many rows each skeleton group holds, varied so they read as the groups of a real List.
const ROWS_PER_GROUP: [usize; 3] = [4, 3, 2];
/// The widths of the skeleton names, as shares of their column.
const NAME_WIDTHS: [f32; 5] = [0.55, 0.4, 0.62, 0.35, 0.48];

#[derive(IntoElement)]
pub struct ListSkeleton;

impl RenderOnce for ListSkeleton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut widths = NAME_WIDTHS.iter().cycle();
        let layout = ColumnLayout::default();
        v_flex()
            .px(px(ROWS_INSET))
            .overflow_hidden()
            .children(ROWS_PER_GROUP.map(|rows| {
                v_flex()
                    .child(group_header())
                    .children((0..rows).map(|_| row(&layout, *widths.next().unwrap_or(&0.5))))
            }))
    }
}

fn group_header() -> Div {
    grid_row()
        .h(px(GROUP_HEIGHT))
        .items_end()
        .pb(px(10.))
        .child(Skeleton::new().w(px(88.)).h(px(12.)))
}

/// A row laid out on the view's own columns, its name `name_width` of its column.
fn row(layout: &ColumnLayout, name_width: f32) -> Div {
    let cells = layout
        .columns
        .iter()
        .map(|column| column_cell(column.width).child(Skeleton::new().w(px(48.)).h(px(10.))));
    grid_row()
        .h(px(ROW_HEIGHT))
        .child(cell(SELECT_WIDTH))
        .child(cell(CHECK_WIDTH).child(Skeleton::new().size(px(14.)).rounded_full()))
        .child(
            name_cell(layout.name_width).child(Skeleton::new().w(relative(name_width)).h(px(10.))),
        )
        .children(cells)
}
