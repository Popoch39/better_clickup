//! The date picker around what opens it: the dates chip of the drawer and the sheet, or the due
//! date of a card. Its panel is kept while the opener shows, and drawn at its size.

use std::sync::Arc;

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::{Anchor, App, ElementId, IntoElement, RenderOnce, Window, px};

use super::panel::DatesPanel;
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_detail::popover_surface::sized_panel;

/// The gap between the opener and the picker under it.
const POPOVER_OFFSET: f32 = 6.;

#[derive(IntoElement)]
pub struct DatesMenu<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    target: EditTarget,
    trigger: T,
    anchor: Anchor,
}

impl<T: Selectable + IntoElement + 'static> DatesMenu<T> {
    /// The picker that `trigger` opens, to set the dates of `target`. `id` tells it from the
    /// other pickers of the window, such as those of the other cards.
    pub fn new(id: impl Into<ElementId>, target: EditTarget, trigger: T) -> Self {
        Self {
            id: id.into(),
            target,
            trigger,
            anchor: Anchor::TopLeft,
        }
    }

    /// The corner of the picker set against the trigger: the top left, under it, by default.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for DatesMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            target,
            trigger,
            anchor,
        } = self;
        let id = Arc::new(id);
        // Kept while the trigger shows, so that the picker keeps its month and its place between
        // two renders.
        let panel = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "panel".into()),
            cx,
            |_, cx| DatesPanel::new(cx),
        );
        let (open, focus_handle) = {
            let panel = panel.read(cx);
            (panel.is_open(), panel.focus_handle().clone())
        };
        let toggled = panel.clone();
        Popover::new(ElementId::NamedChild(id, "popover".into()))
            .appearance(false)
            .anchor(anchor)
            .offset(px(POPOVER_OFFSET))
            .open(open)
            .track_focus(&focus_handle)
            .on_open_change(move |open, _, cx| {
                toggled.update(cx, |panel, cx| {
                    if *open {
                        panel.open(target.clone(), cx);
                    } else {
                        panel.close(cx);
                    }
                });
            })
            .trigger(trigger)
            .content(move |_, _, _| sized_panel(&panel, DatesPanel::layout()))
    }
}
