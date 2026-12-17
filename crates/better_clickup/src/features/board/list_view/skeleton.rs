//! Stands where the rows of the List view will, laid out like them, while the board loads.

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Div, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, px, relative,
};

use super::grid::{
    ACTIONS_WIDTH, ASSIGNEES_WIDTH, CHECK_WIDTH, DUE_WIDTH, GROUP_HEIGHT, PRIORITY_WIDTH,
    ROW_HEIGHT, ROWS_INSET, cell, grid_row, name_cell,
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
        v_flex()
            .px(px(ROWS_INSET))
            .overflow_hidden()
            .children(ROWS_PER_GROUP.map(|rows| {
                v_flex()
                    .child(group_header())
                    .children((0..rows).map(|_| row(*widths.next().unwrap_or(&0.5))))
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

fn row(name_width: f32) -> Div {
    grid_row()
        .h(px(ROW_HEIGHT))
        .child(cell(CHECK_WIDTH).child(Skeleton::new().size(px(14.)).rounded_full()))
        .child(name_cell().child(Skeleton::new().w(relative(name_width)).h(px(10.))))
        .child(cell(ASSIGNEES_WIDTH).child(Skeleton::new().size(px(20.)).rounded_full()))
        .child(cell(DUE_WIDTH).child(Skeleton::new().w(px(48.)).h(px(10.))))
        .child(cell(PRIORITY_WIDTH).child(Skeleton::new().size(px(14.))))
        .child(cell(ACTIONS_WIDTH))
}
