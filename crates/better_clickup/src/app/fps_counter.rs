//! The frames a second the window draws, in a corner of it. Only in debug builds. A view of its
//! own, cached by the root: a new figure draws the counter again, and a frame of the interface
//! reuses it as it was drawn.

use std::time::{Duration, Instant};

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, StyleRefinement, Styled as _, Task, Window,
    div, px, rgb,
};

use super::frame_rate::FrameRate;
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// How often the figure is measured again: often enough to follow an animation, seldom enough
/// to be read.
const SAMPLE: Duration = Duration::from_millis(500);
const WIDTH: f32 = 64.;
const HEIGHT: f32 = 22.;
const MARGIN: f32 = 8.;
const OPACITY: f32 = 0.8;

pub struct FpsCounter {
    frame_rate: FrameRate,
    /// The figure on screen: `None` while the window is at rest.
    shown: Option<u32>,
    _sampling: Task<()>,
}

impl FpsCounter {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            frame_rate: FrameRate::default(),
            shown: None,
            _sampling: Self::sample_regularly(cx),
        }
    }

    /// Where the counter lies in the window: the bottom right corner. A cached view is laid out
    /// from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .bottom(px(MARGIN))
            .right(px(MARGIN))
            .w(px(WIDTH))
            .h(px(HEIGHT))
    }

    /// Counts a frame the window drew at `now`. It does not notify: the figure changes when it
    /// is next sampled, so the counter never asks for a frame of its own per frame drawn.
    pub fn frame_drawn(&mut self, now: Instant) {
        self.frame_rate.frame_drawn(now);
    }

    fn sample_regularly(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |counter, cx| {
            loop {
                cx.background_executor().timer(SAMPLE).await;
                if counter.update(cx, Self::sample).is_err() {
                    break;
                }
            }
        })
    }

    /// Shows the rate measured since the last sample. The frame that draws a new figure after a
    /// rest stands alone, so it is not measured in turn: at rest the counter settles.
    fn sample(&mut self, cx: &mut Context<Self>) {
        let rate = self.frame_rate.take();
        if rate != self.shown {
            self.shown = rate;
            cx.notify();
        }
    }
}

impl Render for FpsCounter {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let figure = match self.shown {
            Some(rate) => format!("{rate} fps"),
            None => "\u{2013} fps".to_owned(),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_ROW))
            .bg(rgb(colors().ink).opacity(OPACITY))
            .text_color(rgb(colors().surface))
            .text_size(px(SMALL_TEXT_SIZE))
            .display_font()
            .child(figure)
    }
}
