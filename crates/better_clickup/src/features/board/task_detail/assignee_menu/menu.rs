//! The assignee menu around what opens it: a chip, the avatars of a card or of a row. Its panel is
//! kept while the opener shows, and drawn at the size of its layout.

use std::sync::Arc;

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, ElementId, Entity, IntoElement, RenderOnce, StyleRefinement, Styled as _, Window,
    px,
};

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
    /// Whether the trigger may grow narrower than what it holds, to stay within its parent.
    shrinks: bool,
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
            shrinks: false,
        }
    }

    /// The corner of the panel set against the trigger: the top left, under it, by default.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// Lets the trigger grow narrower than what it holds when its parent has less room, for a
    /// chip whose names cut short rather than spill over what is next to it.
    pub fn shrinks(mut self) -> Self {
        self.shrinks = true;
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
            shrinks,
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
            // The container of the trigger is what its parent lays out: without it, the trigger
            // keeps the width of what it holds.
            .when(shrinks, |popover| {
                popover.trigger_style(StyleRefinement::default().min_w_0())
            })
            .content(move |_, _, cx| {
                // Read at each render: the panel grows and shrinks with what it lists.
                let layout = panel.read(cx).layout();
                sized_panel(&panel, layout)
            })
    }
}
