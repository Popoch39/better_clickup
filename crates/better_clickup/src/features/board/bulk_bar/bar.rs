//! The bar itself: the count of the checked Tasks with the button that unchecks them, then the
//! changes it makes to them, on the ink of the dock, floating where the dock does.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Styled as _, Window, div, px, rgb,
};

use super::actions::{BAR_HEIGHT, actions};
use crate::components::HoverSurface;
use crate::features::board::state::Board;
use crate::theme::metrics::{SHELL_GAP, dock_shadow};
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// How far above the bottom of the main area the bar floats, as the dock does.
const BOTTOM: f32 = 22. - SHELL_GAP;
const PADDING: f32 = 6.;
/// How far the bar rises into place as it appears.
const RISE: f32 = 10.;
const COUNT_PADDING_LEFT: f32 = 16.;
const COUNT_PADDING_RIGHT: f32 = 6.;
const CLEAR_SIDE: f32 = 28.;
const CLEAR_ICON_SIZE: f32 = 14.;
const CLEAR_HOVER_OPACITY: f32 = 0.08;
/// Names the bar for the tests that look for it.
pub const BULK_BAR_SELECTOR: &str = "bulk-bar";

#[derive(IntoElement)]
pub struct BulkBar {
    board: Entity<Board>,
    task_ids: Rc<[String]>,
    /// How far the bar has appeared, from 0 to 1.
    presence: f32,
    /// How far the bar is slid sideways from the centre, as the dock is.
    shift: f32,
    /// Whether the bar takes the pointer: not while it fades away, its Tasks no longer checked.
    live: bool,
}

impl BulkBar {
    /// The bar of the Tasks `task_ids` of `board`, appeared by `presence`, slid by `shift`.
    pub fn new(board: &Entity<Board>, task_ids: Rc<[String]>, presence: f32, shift: f32) -> Self {
        Self {
            board: board.clone(),
            task_ids,
            presence,
            shift,
            live: true,
        }
    }

    /// Lets the bar take the pointer, or not while it fades away.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }
}

impl RenderOnce for BulkBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let toolbar = h_flex()
            .id("bulk-bar")
            .debug_selector(|| BULK_BAR_SELECTOR.to_owned())
            .relative()
            .items_center()
            .gap(px(2.))
            .p(px(PADDING))
            .rounded_full()
            .bg(rgb(colors().ink_panel))
            .shadow(dock_shadow())
            // The view under the bar takes no pointer through it.
            .occlude()
            .child(count(&self.board, self.task_ids.len()))
            .children(actions(&self.board, &self.task_ids))
            // While it fades away, a veil takes the pointer from the buttons.
            .when(!self.live, |toolbar| {
                toolbar.child(div().absolute().inset_0().occlude())
            });
        // Spans the main area to centre the toolbar; only the toolbar takes the pointer.
        h_flex()
            .absolute()
            .left(px(self.shift))
            .right(px(-self.shift))
            .bottom(px(BOTTOM - RISE * (1. - self.presence)))
            .justify_center()
            .opacity(self.presence)
            .child(toolbar)
    }
}

/// How many Tasks are checked, on the white pill of the dock, and the button that unchecks them.
fn count(board: &Entity<Board>, count: usize) -> impl IntoElement {
    let noun = if count == 1 { "task" } else { "tasks" };
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(BAR_HEIGHT))
        .pl(px(COUNT_PADDING_LEFT))
        .pr(px(COUNT_PADDING_RIGHT))
        .mr(px(6.))
        .rounded_full()
        .bg(rgb(colors().dock_pill))
        .text_color(rgb(colors().on_dock_pill))
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .data_font()
                .font_weight(FontWeight::SEMIBOLD)
                .child(count.to_string()),
        )
        .child(format!("{noun} selected"))
        .child(clear_button(board))
}

/// The round button that unchecks every Task, which Escape does too.
fn clear_button(board: &Entity<Board>) -> impl IntoElement {
    let on_pill: Hsla = rgb(colors().on_dock_pill).into();
    let board = board.clone();
    HoverSurface::new("bulk-clear", px(CLEAR_SIDE / 2.))
        .foreground(on_pill)
        .hover_fill(on_pill.opacity(CLEAR_HOVER_OPACITY))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(CLEAR_SIDE))
        .on_click(move |_, _, cx| board.update(cx, |board, cx| board.clear_checks(cx)))
        .child(Icon::new(IconName::Close).size(px(CLEAR_ICON_SIZE)))
}
