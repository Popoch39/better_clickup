//! Where files dragged from outside the application drop to be attached to the Task shown: the
//! whole panel it is laid over. A veil fades in over the panel while they are above it, and says
//! what dropping them does. The rest of the time it draws nothing and lets the pointer through.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, DragMoveEvent, ElementId, Entity, ExternalPaths, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::features::board::state::Board;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::TEXT_SIZE;

/// Names the veil to the tests that look for it.
pub const DROP_VEIL_SELECTOR: &str = "attachment-drop-veil";
/// How much the veil hides of the panel under it.
const VEIL_OPACITY: f32 = 0.92;
/// How far the dashed frame lies inside the edge of the panel.
const FRAME_INSET: f32 = 10.;
const ICON_SIZE: f32 = 28.;

#[derive(IntoElement)]
pub struct AttachmentDropZone {
    id: ElementId,
    board: Entity<Board>,
    task_id: SharedString,
    radius: Pixels,
}

impl AttachmentDropZone {
    /// The zone over a panel of `board` that shows the Task `task_id`, whose corners are rounded
    /// by `radius`. The panel must be positioned, and the zone its last child.
    pub fn new(
        id: impl Into<ElementId>,
        board: &Entity<Board>,
        task_id: &str,
        radius: Pixels,
    ) -> Self {
        Self {
            id: id.into(),
            board: board.clone(),
            task_id: SharedString::from(task_id.to_owned()),
            radius,
        }
    }
}

impl RenderOnce for AttachmentDropZone {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let over = window.use_keyed_state((self.id.clone(), "over"), cx, |_, _| false);
        // Nothing tells that the files left the window or dropped elsewhere, but the window draws
        // again without a drag.
        if *over.read(cx) && !cx.has_active_drag() {
            over.update(cx, |over, _| *over = false);
        }
        let target = if *over.read(cx) { 1. } else { 0. };
        let shown = ease_control((self.id, "veil"), target, window, cx);
        let (board, task_id) = (self.board, self.task_id);
        div()
            .absolute()
            .inset_0()
            .on_drag_move(move |drag: &DragMoveEvent<ExternalPaths>, _, cx| {
                let inside = drag.bounds.contains(&drag.event.position);
                over.update(cx, |over, cx| {
                    if *over != inside {
                        *over = inside;
                        cx.notify();
                    }
                });
            })
            .on_drop(move |files: &ExternalPaths, _, cx| {
                board.update(cx, |board, cx| {
                    board.attach_paths(&task_id, files.paths().iter().cloned(), cx);
                });
            })
            .when(shown > 0., |zone| zone.child(veil(shown, self.radius)))
    }
}

/// The veil, `shown` of the way in.
fn veil(shown: f32, radius: Pixels) -> Div {
    let surface: Hsla = rgb(colors().surface).into();
    let accent: Hsla = rgb(colors().accent).into();
    let label = v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .rounded(radius - px(FRAME_INSET / 2.))
        .border_2()
        .border_dashed()
        .border_color(accent)
        .text_size(px(TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().ink))
        .child(
            Icon::new(IconName::Paperclip)
                .size(px(ICON_SIZE))
                .text_color(accent),
        )
        .child("Drop to attach to this Task");
    div()
        .debug_selector(|| DROP_VEIL_SELECTOR.to_owned())
        .absolute()
        .inset_0()
        .p(px(FRAME_INSET))
        .rounded(radius)
        .bg(surface.opacity(VEIL_OPACITY))
        .opacity(shown)
        .child(label)
}
