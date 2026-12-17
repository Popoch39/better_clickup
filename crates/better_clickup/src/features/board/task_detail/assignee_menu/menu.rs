//! The assignee menu around what opens it: a chip, the avatars of a card or of a row. Its panel is
//! kept while the opener shows, and drawn at the size of its layout.

use std::sync::Arc;

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::{Anchor, App, ElementId, Entity, IntoElement, RenderOnce, Window, px};

use super::panel::AssigneePanel;
use crate::features::board::state::Board;
use crate::features::board::task_detail::EditTarget;
use crate::features::board::task_detail::popover_surface::sized_panel;

/// The gap between the opener and the panel under it.
const POPOVER_OFFSET: f32 = 6.;

#[derive(IntoElement)]
pub struct AssigneeMenu<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    board: Entity<Board>,
    target: EditTarget,
    trigger: T,
    anchor: Anchor,
}

impl<T: Selectable + IntoElement + 'static> AssigneeMenu<T> {
    /// The menu that `trigger` opens, to change the assignees of `target` among the members of
    /// the List of `board`. `id` tells it from the other menus of the window, such as those of
    /// the other cards.
    pub fn new(
        id: impl Into<ElementId>,
        board: &Entity<Board>,
        target: EditTarget,
        trigger: T,
    ) -> Self {
        Self {
            id: id.into(),
            board: board.clone(),
            target,
            trigger,
            anchor: Anchor::TopLeft,
        }
    }

    /// Opens the panel right-aligned under the trigger, for one near the right of what holds
    /// it.
    pub fn align_right(mut self) -> Self {
        self.anchor = Anchor::TopRight;
        self
    }
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for AssigneeMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            board,
            target,
            trigger,
            anchor,
        } = self;
        let id = Arc::new(id);
        // Kept while the trigger shows, so that the panel keeps its field between two renders.
        let panel = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "panel".into()),
            cx,
            |_, cx| AssigneePanel::new(cx),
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
            .on_open_change(move |open, window, cx| {
                toggled.update(cx, |panel, cx| {
                    if *open {
                        panel.open(board.clone(), target.clone(), window, cx);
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
}
