//! The Filter menu around the button of the toolbar that opens it.

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::{Anchor, App, ElementId, Entity, IntoElement, px};

use super::panel::FilterPanel;
use crate::features::board::task_detail::popover_surface::sized_panel;

/// The gap between the button and the panel under it.
const POPOVER_OFFSET: f32 = 6.;

/// The menu `trigger` opens, showing `panel`. `id` tells it from the menu of the other view.
pub fn filter_menu<T: Selectable + IntoElement + 'static>(
    id: impl Into<ElementId>,
    panel: &Entity<FilterPanel>,
    trigger: T,
    cx: &App,
) -> impl IntoElement {
    let (open, focus_handle) = {
        let panel = panel.read(cx);
        (panel.is_open(), panel.focus_handle().clone())
    };
    let toggled = panel.clone();
    let panel = panel.clone();
    Popover::new(id)
        .appearance(false)
        .anchor(Anchor::TopLeft)
        .offset(px(POPOVER_OFFSET))
        .open(open)
        .track_focus(&focus_handle)
        .on_open_change(move |open, window, cx| {
            toggled.update(cx, |panel, cx| {
                if *open {
                    panel.open(window, cx);
                } else {
                    panel.close(cx);
                }
            });
        })
        .trigger(trigger)
        .content(move |_, _, cx| {
            // Read at each render: the panel grows and shrinks with what it lists.
            let layout = panel.read(cx).layout();
            sized_panel(&panel, layout)
        })
}
