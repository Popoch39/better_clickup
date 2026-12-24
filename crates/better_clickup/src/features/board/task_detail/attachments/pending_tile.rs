//! A file being attached to a Task, as a tile among those of its Attachments: it shimmers over the
//! name of the file until ClickUp takes it.

use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, rgb,
};

use super::tile::{
    BORDER_WIDTH, PREVIEW_HEIGHT, PREVIEW_INSET, PREVIEW_WIDTH, TILE_GAP, TILE_WIDTH, caption,
};
use crate::components::Shimmer;
use crate::features::board::state::PendingAttachment;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_SMALL};
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

/// Names each tile to the tests that look for them.
pub const PENDING_TILE_SELECTOR: &str = "task-pending-attachment";

#[derive(IntoElement)]
pub(super) struct PendingTile {
    number: u64,
    name: SharedString,
}

impl PendingTile {
    pub(super) fn new(pending: &PendingAttachment) -> Self {
        Self {
            number: pending.number,
            name: pending.name.clone(),
        }
    }
}

impl RenderOnce for PendingTile {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let preview = Shimmer::new(PREVIEW_WIDTH)
            .w_full()
            .h(px(PREVIEW_HEIGHT))
            .rounded(px(RADIUS_SMALL));
        let tile = div()
            .debug_selector(|| PENDING_TILE_SELECTOR.to_owned())
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(TILE_GAP))
            .w(px(TILE_WIDTH))
            .p(px(PREVIEW_INSET))
            .rounded(px(RADIUS_CARD))
            .border(px(BORDER_WIDTH))
            .border_color(rgb(colors().border))
            .bg(rgb(colors().surface))
            .child(preview)
            .child(caption(self.name, "Attaching\u{2026}".into()));
        fade_in(tile, ElementId::from(("pending-attachment", self.number)))
    }
}
