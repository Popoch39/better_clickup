//! The control over the Checklists of a Task that shows all their items, or only those not ticked
//! off: two segments in a well, the chosen one raised on a surface, each with how many items it
//! shows.

use gpui_kit::component::h_flex;
use gpui_kit::{
    App, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::components::HoverSurface;
use crate::features::board::state::Board;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const HEIGHT: f32 = 26.;
const RADIUS: f32 = 8.;
/// The well around the segments, and the rounding of a segment inside it.
const INSET: f32 = 2.;
const SEGMENT_RADIUS: f32 = RADIUS - INSET;

#[derive(IntoElement)]
pub struct ChecklistFilter {
    board: Entity<Board>,
    hides_resolved: bool,
    total: usize,
    unresolved: usize,
}

impl ChecklistFilter {
    /// The filter of Checklists of `total` items, `unresolved` of them not ticked off, which
    /// `hides_resolved` items on `board` or not.
    pub fn new(
        board: &Entity<Board>,
        hides_resolved: bool,
        total: usize,
        unresolved: usize,
    ) -> Self {
        Self {
            board: board.clone(),
            hides_resolved,
            total,
            unresolved,
        }
    }
}

impl RenderOnce for ChecklistFilter {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let all = segment(&self.board, Segment::All, self.total, !self.hides_resolved);
        let open = segment(
            &self.board,
            Segment::NotDone,
            self.unresolved,
            self.hides_resolved,
        );
        h_flex()
            .flex_none()
            .h(px(HEIGHT))
            .p(px(INSET))
            .rounded(px(RADIUS))
            .bg(rgb(colors().background))
            .child(all)
            .child(open)
    }
}

#[derive(Clone, Copy)]
enum Segment {
    All,
    NotDone,
}

impl Segment {
    fn id(self) -> &'static str {
        match self {
            Self::All => "checklist-filter-all",
            Self::NotDone => "checklist-filter-not-done",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::NotDone => "Not done",
        }
    }

    /// Whether choosing the segment hides the items ticked off.
    fn hides_resolved(self) -> bool {
        matches!(self, Self::NotDone)
    }
}

/// The segment `segment` showing `count` items, raised on a surface once `chosen`; a click
/// chooses it.
fn segment(board: &Entity<Board>, segment: Segment, count: usize, chosen: bool) -> HoverSurface {
    let palette = colors();
    let (text, number) = if chosen {
        (palette.text_strong, palette.muted)
    } else {
        (palette.muted, palette.muted)
    };
    let board = board.clone();
    let surface = HoverSurface::new(segment.id(), px(SEGMENT_RADIUS))
        .foreground(rgb(text))
        .flex()
        .items_center()
        .gap(px(6.))
        .h_full()
        .px(px(10.))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| {
                board.set_hides_resolved_items(segment.hides_resolved(), cx);
            });
        })
        .child(segment.label())
        .child(
            div()
                .display_font()
                .text_color(rgb(number))
                .child(SharedString::from(count.to_string())),
        );
    if chosen {
        surface
            .resting(rgb(palette.surface))
            .hover_fill(rgb(palette.surface))
    } else {
        surface
    }
}
