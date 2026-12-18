//! The tag menu around what opens it: a chip, or the Tags button of the bulk bar. Its panel is kept while the chip shows, and drawn at
//! the size of its layout.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::{Anchor, App, ElementId, Entity, IntoElement, RenderOnce, Window, px};

use super::panel::TagPanel;
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::sized_panel;

/// The gap between the opener and the panel under it.
const POPOVER_OFFSET: f32 = 6.;

#[derive(IntoElement)]
pub struct TagMenu<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    board: Entity<Board>,
    task_ids: Rc<[String]>,
    /// Whether the Tasks are those checked in the List view, changed together under one Undo
    /// toast.
    bulk: bool,
    trigger: T,
    anchor: Anchor,
}

impl<T: Selectable + IntoElement + 'static> TagMenu<T> {
    /// The menu that `trigger` opens, to change the tags of the Task `task_id` of `board`
    /// among those of its Space. `id` tells it from the other menus of the window.
    pub fn new(id: impl Into<ElementId>, board: &Entity<Board>, task_id: &str, trigger: T) -> Self {
        Self {
            bulk: false,
            ..Self::for_tasks(id, board, Rc::from([task_id.to_owned()]), trigger)
        }
    }

    /// The menu that `trigger` opens, to give the Tasks `task_ids` of `board`, those checked in
    /// the List view, a tag, or take it off them all, under one Undo toast.
    pub fn for_tasks(
        id: impl Into<ElementId>,
        board: &Entity<Board>,
        task_ids: Rc<[String]>,
        trigger: T,
    ) -> Self {
        Self {
            id: id.into(),
            board: board.clone(),
            task_ids,
            bulk: true,
            trigger,
            anchor: Anchor::TopLeft,
        }
    }

    /// The corner of the panel set against the trigger: the top left, under it, by default.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for TagMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            board,
            task_ids,
            bulk,
            trigger,
            anchor,
        } = self;
        let id = Arc::new(id);
        // Kept while the trigger shows, so that the panel keeps its field between two renders.
        let panel = window.use_keyed_state(
            ElementId::NamedChild(id.clone(), "panel".into()),
            cx,
            |_, cx| TagPanel::new(cx),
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
                        panel.open(board.clone(), task_ids.clone(), bulk, window, cx);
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
