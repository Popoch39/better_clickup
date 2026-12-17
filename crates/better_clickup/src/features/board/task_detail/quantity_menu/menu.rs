//! The quantity popover around what opens it, a chip. Its panel is kept while the chip shows.

use std::sync::Arc;

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::{App, ElementId, Entity, IntoElement, RenderOnce, Window, px};

use super::panel::QuantityPanel;
use super::quantity::Quantity;
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::sized_panel;

/// The gap between the opener and the panel under it.
const POPOVER_OFFSET: f32 = 6.;

#[derive(IntoElement)]
pub struct QuantityMenu<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    board: Entity<Board>,
    task_id: String,
    quantity: Quantity,
    trigger: T,
}

impl<T: Selectable + IntoElement + 'static> QuantityMenu<T> {
    /// The popover that `trigger` opens, to set `quantity` of the Task `task_id` of `board`.
    /// `id` tells it from the other popovers of the window.
    pub fn new(
        id: impl Into<ElementId>,
        board: &Entity<Board>,
        task_id: &str,
        quantity: Quantity,
        trigger: T,
    ) -> Self {
        Self {
            id: id.into(),
            board: board.clone(),
            task_id: task_id.to_owned(),
            quantity,
            trigger,
        }
    }
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for QuantityMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            board,
            task_id,
            quantity,
            trigger,
        } = self;
        let id = Arc::new(id);
        // Kept while the trigger shows, so that the panel keeps its field between two renders.
        let panel = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "panel".into()),
            cx,
            move |_, cx| QuantityPanel::new(quantity, cx),
        );
        let (open, focus_handle) = {
            let panel = panel.read(cx);
            (panel.is_open(), panel.focus_handle().clone())
        };
        let toggled = panel.clone();
        Popover::new(ElementId::NamedChild(id, "popover".into()))
            .appearance(false)
            .offset(px(POPOVER_OFFSET))
            .open(open)
            .track_focus(&focus_handle)
            .on_open_change(move |open, window, cx| {
                toggled.update(cx, |panel, cx| {
                    if *open {
                        panel.open(board.clone(), &task_id, window, cx);
                    } else {
                        panel.close(cx);
                    }
                });
            })
            .trigger(trigger)
            .content(move |_, _, _| sized_panel(&panel, QuantityPanel::layout()))
    }
}
