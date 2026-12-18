//! "Updated … ago" in the header of Home: how fresh its Tasks are, which turns into a warning
//! once a load failed, as the board header says it. Clicking it loads Home again. A view of its
//! own, cached by Home: the clock ageing the label and the pointer over it draw it alone.

use gpui_kit::component::h_flex;
use gpui_kit::{
    Context, EventEmitter, IntoElement, ParentElement as _, Render, StyleRefinement, Styled as _,
    Window, px, rgb,
};

use crate::components::HoverSurface;
use crate::features::board::{Freshness, freshness_label};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// Wide enough for "ClickUp unreachable · updated 59m ago" and its sign.
const WIDTH: f32 = 280.;
/// As high as the search button beside it, which it is centred on.
const HEIGHT: f32 = 40.;
const SURFACE_HEIGHT: f32 = 28.;

/// The user asks Home to load again.
pub struct ReloadAsked;

#[derive(Default)]
pub struct UpdatedLabel {
    /// How fresh Home is; none before a load succeeded, when the label shows nothing.
    freshness: Option<Freshness>,
}

impl EventEmitter<ReloadAsked> for UpdatedLabel {}

impl UpdatedLabel {
    /// Where the label lies in the header. A cached view is laid out from this style, not from
    /// its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
    }

    /// Says how fresh Home is, drawing the label again only when it reads otherwise.
    pub fn set_freshness(&mut self, freshness: Option<Freshness>, cx: &mut Context<Self>) {
        if self.freshness != freshness {
            self.freshness = freshness;
            cx.notify();
        }
    }
}

impl Render for UpdatedLabel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.freshness.clone().map(|freshness| {
            HoverSurface::new("home-updated", px(RADIUS_ROW))
                .foreground(rgb(colors().muted))
                .flex()
                .items_center()
                .h(px(SURFACE_HEIGHT))
                .px(px(8.))
                .text_size(px(SMALL_TEXT_SIZE))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ReloadAsked)))
                .child(freshness_label(freshness))
        });
        h_flex()
            .size_full()
            .items_center()
            .justify_end()
            .children(label)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{AppContext as _, TestAppContext};

    use super::*;

    fn updated(ago: &str, stale: bool) -> Option<Freshness> {
        Some(Freshness::Updated {
            ago: ago.to_owned(),
            stale,
        })
    }

    #[test]
    fn the_label_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (label, cx) = cx.add_window_view(|_, _| UpdatedLabel::default());
        cx.run_until_parked();
        for freshness in [
            updated("just now", false),
            updated("2m ago", true),
            Some(Freshness::Unreachable {
                ago: "2m ago".to_owned(),
            }),
            None,
        ] {
            label.update(cx, |label, cx| label.set_freshness(freshness, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn the_label_draws_again_only_when_it_reads_otherwise() {
        let mut cx = TestAppContext::single();
        let label = cx.new(|_| UpdatedLabel::default());
        let notified = Rc::new(Cell::new(0));
        let counted = Rc::clone(&notified);
        let _observer =
            cx.update(|cx| cx.observe(&label, move |_, _| counted.set(counted.get() + 1)));

        for freshness in [
            updated("just now", false),
            updated("just now", false),
            updated("1m ago", false),
        ] {
            label.update(&mut cx, |label, cx| label.set_freshness(freshness, cx));
        }

        assert_eq!(notified.get(), 2);
    }
}
