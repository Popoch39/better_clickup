//! What a click on a Custom Field does, as ClickUp has it: a dropdown or labels open the menu of
//! their options, a text, a number or an amount the panel it is typed in, and a checkbox ticks or
//! unticks at once. Other kinds read only. The opener is a surface the drawer or the sheet lays.

use std::sync::Arc;

use clickup::{CustomField, FieldKind};
use gpui_kit::component::popover::Popover;
use gpui_kit::{AnyElement, App, ElementId, Entity, IntoElement, RenderOnce, Window, px};

use super::choice_panel::ChoicePanel;
use super::text_panel::TextPanel;
use crate::components::HoverSurface;
use crate::features::board::field_edit::is_typed;
use crate::features::board::state::Board;
use crate::features::board::task_detail::popover_surface::sized_panel;

/// The gap between the opener and the panel under it.
const POPOVER_OFFSET: f32 = 6.;

/// How a field changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Editing {
    Choices,
    Typed,
    Checkbox,
}

impl Editing {
    fn of(kind: &FieldKind) -> Option<Self> {
        match kind {
            FieldKind::Dropdown(_) | FieldKind::Labels(_) => Some(Self::Choices),
            FieldKind::Checkbox => Some(Self::Checkbox),
            kind if is_typed(kind) => Some(Self::Typed),
            _ => None,
        }
    }
}

/// The Task and the field an opener changes.
struct Target {
    board: Entity<Board>,
    task_id: String,
    field_id: String,
}

#[derive(IntoElement)]
pub struct FieldEditor {
    id: ElementId,
    target: Target,
    editing: Editing,
    trigger: HoverSurface,
}

impl FieldEditor {
    /// What `trigger` does to `field` of the Task `task_id` of `board`; none for a field this
    /// client reads only. `id` tells it from the other openers of the window.
    pub fn new(
        id: impl Into<ElementId>,
        board: &Entity<Board>,
        task_id: &str,
        field: &CustomField,
        trigger: HoverSurface,
    ) -> Option<Self> {
        Some(Self {
            id: id.into(),
            target: Target {
                board: board.clone(),
                task_id: task_id.to_owned(),
                field_id: field.id.clone(),
            },
            editing: Editing::of(&field.kind)?,
            trigger,
        })
    }

    /// Whether this client changes `field`.
    pub fn edits(field: &CustomField) -> bool {
        Editing::of(&field.kind).is_some()
    }
}

impl RenderOnce for FieldEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            target,
            editing,
            trigger,
        } = self;
        match editing {
            Editing::Checkbox => checkbox(target, trigger),
            Editing::Choices => choice_popover(Arc::new(id), target, trigger, window, cx),
            Editing::Typed => text_popover(Arc::new(id), target, trigger, window, cx),
        }
    }
}

/// The opener of a checkbox, which ticks it or unticks it.
fn checkbox(target: Target, trigger: HoverSurface) -> AnyElement {
    trigger
        .on_click(move |_, _, cx| {
            target.board.update(cx, |board, cx| {
                board.toggle_field_checkbox(&target.task_id, &target.field_id, cx);
            });
        })
        .into_any_element()
}

/// The menu of the options of a dropdown or of labels around its opener. Its panel is kept while
/// the opener shows, and drawn at the size of its layout.
fn choice_popover(
    id: Arc<ElementId>,
    target: Target,
    trigger: HoverSurface,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    // Kept while the trigger shows, so that the panel keeps its field between two renders.
    let panel = window.use_keyed_state(
        ElementId::NamedChild(id.clone(), "panel".into()),
        cx,
        |_, cx| ChoicePanel::new(cx),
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
                    let Target {
                        board,
                        task_id,
                        field_id,
                    } = &target;
                    panel.open(board.clone(), task_id, field_id, window, cx);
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
        .into_any_element()
}

/// The panel a text, a number or an amount is typed in, around its opener. Its panel is kept
/// while the opener shows.
fn text_popover(
    id: Arc<ElementId>,
    target: Target,
    trigger: HoverSurface,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let panel = window.use_keyed_state(
        ElementId::NamedChild(id.clone(), "panel".into()),
        cx,
        |_, cx| TextPanel::new(cx),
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
                    let Target {
                        board,
                        task_id,
                        field_id,
                    } = &target;
                    panel.open(board.clone(), task_id, field_id, window, cx);
                } else {
                    panel.close(cx);
                }
            });
        })
        .trigger(trigger)
        .content(move |_, _, _| sized_panel(&panel, TextPanel::layout()))
        .into_any_element()
}
