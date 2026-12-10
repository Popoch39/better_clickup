//! The message that a move ClickUp refused was rolled back, floating above the dock until it
//! is closed or hides by itself.

use gpui_kit::assets::IconName;
use gpui_kit::base::Presence;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, px, rgb,
};

use super::dock::DOCK_REACH;
use super::state::Board;
use crate::components::HoverSurface;
use crate::format::move_failure_message;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_ROW, SHELL_GAP, lifted_shadow};
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::{BORDER, DANGER, INK, MUTED, SURFACE};
use crate::theme::typography::SMALL_TEXT_SIZE;

/// How far above the bottom of the Board view the message floats: over the dock, with the gap of
/// the shell between them.
const BOTTOM: f32 = DOCK_REACH + SHELL_GAP;
const MAX_WIDTH: f32 = 440.;
const ICON_SIZE: f32 = 16.;
const CLOSE_SIDE: f32 = 28.;
const CLOSE_ICON_SIZE: f32 = 14.;
/// How far below its place the message starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

#[derive(IntoElement)]
pub struct MoveFailureToast {
    board: Entity<Board>,
    /// How far the message is slid sideways from the centre, with the dock it floats over.
    shift: f32,
}

impl MoveFailureToast {
    pub fn new(board: &Entity<Board>) -> Self {
        Self {
            board: board.clone(),
            shift: 0.,
        }
    }

    /// Slides the message sideways by `shift` logical pixels, left when negative, to stay over
    /// the dock.
    pub fn shift(mut self, shift: f32) -> Self {
        self.shift = shift;
        self
    }
}

impl RenderOnce for MoveFailureToast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let failure = self.board.read(cx).move_failure();
        let shown = failure.is_some_and(|failure| failure.shown);
        let text = failure.map(|failure| {
            let title: SharedString =
                format!("Could not move \u{201c}{}\u{201d}", failure.task_name).into();
            (title, move_failure_message(&failure.error))
        });
        let presence = Presence::new("move-failure", shown)
            .transition(motion::eased(CONTROL))
            .sample(window, cx);
        // Spans the Board view to centre the message; only the message takes the pointer.
        let layer = h_flex()
            .absolute()
            .left(px(self.shift))
            .right(px(-self.shift))
            .bottom(px(BOTTOM))
            .justify_center();
        match text.filter(|_| presence.should_render()) {
            Some((title, message)) => {
                layer.child(toast(&self.board, title, message, presence.progress))
            }
            None => layer,
        }
    }
}

/// The message itself, faded in and risen by `progress` from 0 to 1.
fn toast(
    board: &Entity<Board>,
    title: SharedString,
    message: SharedString,
    progress: f32,
) -> AnyElement {
    let board = board.clone();
    let close = HoverSurface::new("move-failure-close", px(RADIUS_ROW))
        .foreground(rgb(MUTED))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(CLOSE_SIDE))
        .on_click(move |_, _, cx| {
            board.update(cx, |board, cx| board.dismiss_move_failure(cx));
        })
        .child(Icon::new(IconName::Close).size(px(CLOSE_ICON_SIZE)));
    let text = v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .pt(px(4.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(INK))
                .truncate()
                .child(title),
        )
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(MUTED))
                .child(message),
        );
    h_flex()
        .id("move-failure")
        .relative()
        .top(px(RISE * (1. - progress)))
        .opacity(progress)
        .max_w(px(MAX_WIDTH))
        .items_start()
        .gap(px(10.))
        .py(px(8.))
        .pl(px(14.))
        .pr(px(8.))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(RADIUS_CARD))
        .shadow(lifted_shadow(1.))
        // The board under the message takes no pointer through it.
        .occlude()
        .child(
            div().flex_none().pt(px(6.)).child(
                Icon::new(IconName::TriangleAlert)
                    .size(px(ICON_SIZE))
                    .text_color(rgb(DANGER)),
            ),
        )
        .child(text)
        .child(close)
        .into_any_element()
}
