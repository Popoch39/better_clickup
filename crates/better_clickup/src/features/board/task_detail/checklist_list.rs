//! The Checklists of a Task, as the Spatial sheet lists them: each under its name with how many
//! of its items are ticked off, then one row per item, a box ticked once the item is, and its
//! name, faded and struck through once ticked. A nested item sits indented under its parent.
//! Clicking a row ticks its item off or back; a filter over the Checklists hides the items
//! ticked off, which fold away, or shows them again.

use clickup::{Checklist, ChecklistItem, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, Hsla, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, px, rgb,
};

use super::ChecklistFilter;
use crate::components::{HoverSurface, ProgressRing};
use crate::features::board::state::Board;
use crate::theme::motion::{ease_control, fade_in};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const CHECKLIST_GAP: f32 = 22.;
/// The space between the header and the rows.
const ROWS_GAP: f32 = 8.;
/// The ring of a Checklist, and the count beside it: the List header's, a size smaller.
const RING_SIDE: f32 = 34.;
const COUNT_SIZE: f32 = 16.;
/// The height of a row: its name stays on one line.
const ROW_HEIGHT: f32 = 32.;
/// The space under each row, inside its place, so that it folds away with the row.
const ROW_GAP: f32 = 2.;
const PLACE_HEIGHT: f32 = ROW_HEIGHT + ROW_GAP;
/// The rounding of the hover fill of a row, as the design's `.ck` label.
const ROW_RADIUS: f32 = 10.;
/// How far each level of nesting pushes an item right.
const INDENT: f32 = 22.;
/// The box, as large as the checkbox of the design.
const BOX_SIDE: f32 = 16.;
const BOX_RADIUS: f32 = 4.;
const BOX_EDGE: f32 = 1.5;
const TICK_SIZE: f32 = 11.;
/// The name of a Checklist ClickUp sends without one.
const UNNAMED: &str = "Checklist";

/// The Checklists of a Task, one after the other.
#[derive(IntoElement)]
pub struct ChecklistList {
    task_id: SharedString,
    board: Entity<Board>,
    checklists: Vec<ChecklistBlock>,
}

impl ChecklistList {
    /// The Checklists of `task`, whose items tick off on `board`; none for a Task without
    /// any.
    pub fn of(task: &Task, board: &Entity<Board>) -> Option<Self> {
        (!task.checklists.is_empty()).then(|| Self {
            task_id: SharedString::from(task.id.clone()),
            board: board.clone(),
            checklists: task.checklists.iter().map(ChecklistBlock::new).collect(),
        })
    }

    /// How many items the Checklists have, and how many of them are not ticked off.
    fn counts(&self) -> (usize, usize) {
        self.checklists
            .iter()
            .fold((0, 0), |(total, unresolved), checklist| {
                (
                    total + checklist.total,
                    unresolved + checklist.total - checklist.resolved,
                )
            })
    }
}

impl RenderOnce for ChecklistList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hides = self.board.read(cx).hides_resolved_items();
        let (total, unresolved) = self.counts();
        // The filter shows once, over the first Checklist, when there is something to filter.
        let mut filter =
            (total > 0).then(|| ChecklistFilter::new(&self.board, hides, total, unresolved));
        let target = RowTarget {
            task_id: self.task_id,
            board: self.board,
            hides,
        };
        let mut blocks = Vec::with_capacity(self.checklists.len());
        for checklist in self.checklists {
            blocks.push(checklist.block(filter.take(), &target, window, cx));
        }
        v_flex().gap(px(CHECKLIST_GAP)).children(blocks)
    }
}

/// What a click on a row acts on, and whether the rows ticked off are hidden.
struct RowTarget {
    task_id: SharedString,
    board: Entity<Board>,
    hides: bool,
}

/// What a Checklist shows: its name, how far it is, and its items.
struct ChecklistBlock {
    id: SharedString,
    name: SharedString,
    resolved: usize,
    total: usize,
    rows: Vec<ItemRow>,
}

impl ChecklistBlock {
    fn new(checklist: &Checklist) -> Self {
        let name = if checklist.name.trim().is_empty() {
            SharedString::new_static(UNNAMED)
        } else {
            SharedString::from(checklist.name.clone())
        };
        Self {
            id: SharedString::from(checklist.id.clone()),
            name,
            resolved: checklist.resolved_count(),
            total: checklist.items.len(),
            rows: checklist.items.iter().map(ItemRow::new).collect(),
        }
    }

    /// The header, with `filter` on its right when given, then the rows; once every row is
    /// hidden, a line that says all is done.
    fn block(
        self,
        filter: Option<ChecklistFilter>,
        target: &RowTarget,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let all_hidden = target.hides && self.total > 0 && self.resolved == self.total;
        let header = header(&self.id, self.name, self.resolved, self.total).children(filter);
        let rows: Vec<AnyElement> = self
            .rows
            .into_iter()
            .filter_map(|row| row.place(&self.id, target, window, cx))
            .collect();
        let all_done = all_hidden.then(|| all_done_line(&self.id));
        v_flex()
            .child(header)
            .child(v_flex().pt(px(ROWS_GAP)).children(rows).children(all_done))
    }
}

/// The ring of the items of the Checklist `checklist_id` ticked off, and beside it its name
/// over "resolved/total done", as the List header shows how far its List is.
fn header(checklist_id: &SharedString, name: SharedString, resolved: usize, total: usize) -> Div {
    let palette = colors();
    let ring = ProgressRing::new(
        (ElementId::from(checklist_id.clone()), "progress"),
        resolved,
        total,
    )
    .side(RING_SIDE);
    let title = div()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.muted))
        .child(name);
    let count = h_flex()
        .items_baseline()
        .gap(px(5.))
        .child(
            div()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(COUNT_SIZE))
                .text_color(rgb(palette.ink))
                .child(SharedString::from(format!("{resolved}/{total}"))),
        )
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(palette.muted))
                .child("done"),
        );
    h_flex().items_center().gap(px(10.)).child(ring).child(
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(1.))
            .child(title)
            .child(count),
    )
}

/// The line that takes the place of a Checklist whose items are all ticked off and hidden.
fn all_done_line(checklist_id: &SharedString) -> impl IntoElement {
    let line = h_flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .px(px(8.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE + 2.))
                .text_color(rgb(colors().status_done)),
        )
        .child("Everything here is done");
    fade_in(line, (ElementId::from(checklist_id.clone()), "all-done"))
}

/// What a row shows of an item.
struct ItemRow {
    id: SharedString,
    name: SharedString,
    resolved: bool,
    depth: usize,
}

impl ItemRow {
    fn new(item: &ChecklistItem) -> Self {
        Self {
            id: SharedString::from(item.id.clone()),
            name: SharedString::from(item.name.clone()),
            resolved: item.resolved,
            depth: item.depth,
        }
    }

    /// The place of the row, which folds away while the items ticked off are hidden, the row
    /// fading with it; none once folded. The row has a set height, so the place folds from it.
    fn place(
        self,
        checklist_id: &SharedString,
        target: &RowTarget,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let id = ElementId::from(self.id.clone());
        let hidden_target = if target.hides && self.resolved {
            1.
        } else {
            0.
        };
        // Eased on every render, folded or not, so that the row unfolds from where it was.
        let hidden = ease_control((id.clone(), "hidden"), hidden_target, window, cx);
        if hidden >= 1. {
            return None;
        }
        let row = self.row(id, checklist_id, target, window, cx);
        let place = div()
            .flex_none()
            .h(px(PLACE_HEIGHT * (1. - hidden)))
            .overflow_hidden()
            .opacity(1. - hidden)
            .child(row.h(px(ROW_HEIGHT)));
        Some(place.into_any_element())
    }

    /// The box, then the name, indented by the depth of the item; a click ticks it off or back.
    fn row(
        self,
        id: ElementId,
        checklist_id: &SharedString,
        target: &RowTarget,
        window: &mut Window,
        cx: &mut App,
    ) -> HoverSurface {
        let done_target = if self.resolved { 1. } else { 0. };
        let done = ease_control((id.clone(), "done"), done_target, window, cx);
        let name_target: Hsla = rgb(if self.resolved {
            colors().muted
        } else {
            colors().text_strong
        })
        .into();
        let name_color = ease_control((id.clone(), "name"), name_target, window, cx);
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(name_color)
            .when(self.resolved, Div::line_through)
            .child(self.name);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a Checklist nests a handful of levels at most"
        )]
        let indent = INDENT * self.depth as f32;
        let (board, task_id, checklist_id, item_id) = (
            target.board.clone(),
            target.task_id.clone(),
            checklist_id.clone(),
            self.id,
        );
        HoverSurface::new(id, px(ROW_RADIUS))
            .hover_fill(rgb(colors().well))
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(8. + indent))
            .pr(px(8.))
            .on_click(move |_, _, cx| {
                board.update(cx, |board, cx| {
                    board.toggle_checklist_item(&task_id, &checklist_id, &item_id, cx);
                });
            })
            .child(check_box(done))
            .child(name)
    }
}

/// The box of an item: an edge around white, which fills with ink under a white tick as `done`
/// goes from 0 to 1.
fn check_box(done: f32) -> Div {
    let fill = div()
        .absolute()
        .inset_0()
        .rounded(px(BOX_RADIUS))
        .bg(rgb(colors().ink).opacity(done))
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::new(IconName::Check)
                .size(px(TICK_SIZE))
                .text_color(rgb(colors().on_ink).opacity(done)),
        );
    let inside = div()
        .size_full()
        .rounded(px(BOX_RADIUS - BOX_EDGE))
        .bg(rgb(colors().surface));
    div()
        .relative()
        .flex_none()
        .size(px(BOX_SIDE))
        .p(px(BOX_EDGE))
        .rounded(px(BOX_RADIUS))
        .bg(rgb(colors().border_strong))
        .child(inside)
        .child(fill)
}
