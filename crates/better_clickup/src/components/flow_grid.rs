//! A grid of cells of one height whose cells glide to their new place as others leave it or come
//! back, instead of jumping: a cell that leaves fades out where it stood, one that comes back
//! fades in at its place, and the grid eases to its new height. Each cell is laid over the grid
//! by hand so that its place can ease, which is why every cell is as high as the others.

use std::sync::Arc;

use gpui_kit::base::{Presence, transition};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, relative,
};

use crate::theme::motion::{LEAVE, SLOW, eased};

/// A cell of a [`FlowGrid`].
pub struct FlowCell {
    key: SharedString,
    shown: bool,
    content: AnyElement,
}

impl FlowCell {
    /// `content` in the cell named `key`, unique in its grid: the cell keeps its place and
    /// its fade across frames by it.
    pub fn new(key: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            key: key.into(),
            shown: true,
            content: content.into_any_element(),
        }
    }

    /// Whether the cell shows, or leaves the grid.
    pub fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }
}

/// Fills the width it is given, `columns` cells across, and is as high as its rows.
#[derive(IntoElement)]
pub struct FlowGrid {
    id: SharedString,
    geometry: Geometry,
    cells: Vec<FlowCell>,
}

impl FlowGrid {
    /// An empty grid named `id`, unique in its window, of `columns` columns of cells
    /// `cell_height` pixels high.
    pub fn new(id: impl Into<SharedString>, columns: usize, cell_height: f32) -> Self {
        Self {
            id: id.into(),
            geometry: Geometry {
                columns: columns.max(1),
                cell_height,
                column_gap: 0.,
                row_gap: 0.,
            },
            cells: Vec::new(),
        }
    }

    /// The room between two columns and between two rows, in pixels.
    pub fn gaps(mut self, column_gap: f32, row_gap: f32) -> Self {
        self.geometry.column_gap = column_gap;
        self.geometry.row_gap = row_gap;
        self
    }

    /// Adds `cells`, laid in their order, row by row.
    pub fn cells(mut self, cells: impl IntoIterator<Item = FlowCell>) -> Self {
        self.cells.extend(cells);
        self
    }
}

impl RenderOnce for FlowGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            geometry,
            cells,
        } = self;
        let shown = cells.iter().filter(|cell| cell.shown).count();
        let target = geometry.height(shown);
        let height = transition((id.clone(), "height"), target, eased(SLOW), window, cx);
        let grid = Arc::new(ElementId::Name(id));
        let mut next_slot = 0;
        let (mut staying, mut leaving) = (Vec::new(), Vec::new());
        for cell in cells {
            let slot = cell.shown.then(|| {
                next_slot += 1;
                next_slot - 1
            });
            let shown = cell.shown;
            let Some(placed) = place(&grid, &geometry, cell, slot, window, cx) else {
                continue;
            };
            if shown {
                staying.push(placed);
            } else {
                leaving.push(placed);
            }
        }
        // While the height eases, the cells coming into a new row stay inside the grid rather
        // than over what follows it.
        let easing = (height - target).abs() > 0.5;
        div()
            .relative()
            .w_full()
            .h(px(height.max(0.)))
            .when(easing, |grid| grid.overflow_hidden())
            // Painted last, the cells that stay take the pointer over those leaving under them.
            .children(leaving)
            .children(staying)
    }
}

/// `cell` at the place of `slot`, gliding there from where it was, as visible as its fade
/// says; at the place it last had while it leaves, `slot` none; nothing once it has left.
fn place(
    grid: &Arc<ElementId>,
    geometry: &Geometry,
    cell: FlowCell,
    slot: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Div> {
    let id = ElementId::NamedChild(grid.clone(), cell.key);
    let presence = Presence::new((id.clone(), "presence"), slot.is_some())
        .transition(eased(LEAVE))
        .sample(window, cx);
    if !presence.should_render() {
        return None;
    }
    let slot = remembered_slot(&id, slot, window, cx);
    let (column, row) = geometry.position(slot);
    let column = transition((id.clone(), "column"), column, eased(SLOW), window, cx);
    let row = transition((id, "row"), row, eased(SLOW), window, cx);
    let (inset_start, inset_end) = geometry.insets(column);
    let columns = geometry.columns as f32;
    Some(
        div()
            .absolute()
            .top(px(row * (geometry.cell_height + geometry.row_gap)))
            .left(relative(column / columns))
            .w(relative(1. / columns))
            .h(px(geometry.cell_height))
            .pl(px(inset_start))
            .pr(px(inset_end))
            .opacity(presence.progress)
            .child(cell.content),
    )
}

/// The slot of the cell `id`: `slot` while it shows, which it remembers, and the last one it
/// had while it leaves.
fn remembered_slot(
    id: &ElementId,
    slot: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> usize {
    let key = ElementId::NamedChild(Arc::new(id.clone()), "slot".into());
    let remembered = window.use_keyed_state(key, cx, |_, _| slot.unwrap_or_default());
    match slot {
        Some(slot) => {
            if *remembered.read(cx) != slot {
                remembered.update(cx, |remembered, _| *remembered = slot);
            }
            slot
        }
        None => *remembered.read(cx),
    }
}

/// How the cells of a grid are laid.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    columns: usize,
    cell_height: f32,
    column_gap: f32,
    row_gap: f32,
}

impl Geometry {
    /// How high the grid is with `cells` cells.
    fn height(&self, cells: usize) -> f32 {
        let rows = cells.div_ceil(self.columns);
        if rows == 0 {
            return 0.;
        }
        let rows = rows as f32;
        rows * self.cell_height + (rows - 1.) * self.row_gap
    }

    /// The column and the row of `slot`, counted row by row.
    fn position(&self, slot: usize) -> (f32, f32) {
        ((slot % self.columns) as f32, (slot / self.columns) as f32)
    }

    /// The room a cell in `column` leaves on its start and its end, inside the share of the
    /// width each column is laid in: every cell is as wide, and the gaps fall between them. A
    /// fractional column, as a cell glides, lies between the two.
    fn insets(&self, column: f32) -> (f32, f32) {
        let columns = self.columns as f32;
        let step = self.column_gap / columns;
        (column * step, (columns - 1. - column) * step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry() -> Geometry {
        Geometry {
            columns: 3,
            cell_height: 50.,
            column_gap: 15.,
            row_gap: 10.,
        }
    }

    #[test]
    fn a_grid_is_as_high_as_its_rows_and_the_gaps_between_them() {
        assert_eq!(geometry().height(4), 50. * 2. + 10.);
    }

    #[test]
    fn a_grid_without_cells_takes_no_room() {
        assert_eq!(geometry().height(0), 0.);
    }

    #[test]
    fn cells_are_laid_row_by_row() {
        assert_eq!(geometry().position(4), (1., 1.));
    }

    #[test]
    fn the_cells_of_each_column_are_as_wide() {
        let widths: Vec<f32> = (0..3)
            .map(|column| {
                let (start, end) = geometry().insets(column as f32);
                start + end
            })
            .collect();
        assert_eq!(widths, [10., 10., 10.]);
    }

    #[test]
    fn the_gap_falls_between_two_cells() {
        let (_, first_end) = geometry().insets(0.);
        let (second_start, _) = geometry().insets(1.);
        assert_eq!(first_end + second_start, 15.);
    }
}
