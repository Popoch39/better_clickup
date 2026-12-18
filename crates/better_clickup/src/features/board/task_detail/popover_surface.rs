//! The surface of a popover a chip or a mark opens, such as the date picker or the priority menu: a
//! floating panel of the Spatial design that comes down the last pixels out of what opened it as
//! it fades in.

use gpui_kit::component::v_flex;
use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, Div, ElementId, Entity, ParentElement as _,
    Render, StyleRefinement, Styled as _, div, px, rgb,
};

use crate::theme::metrics::{RADIUS_PANEL, popover_shadow};
use crate::theme::motion::{EASE, OVERLAY, QUICK};
use crate::theme::palette::colors;

/// How far above its place the panel starts as it comes in: out of what it opens below.
const ENTER_OFFSET: f32 = 6.;
/// How far up the panel goes as it leaves, back into what opened it.
const LEAVE_OFFSET: f32 = 4.;

/// The panel, empty, laid out as a column.
pub fn surface() -> Div {
    v_flex()
        .size_full()
        .overflow_hidden()
        .rounded(px(RADIUS_PANEL))
        .border_1()
        .border_color(rgb(colors().border))
        .bg(rgb(colors().surface))
        .text_color(rgb(colors().ink))
}

/// Holds `panel`, the view a popover shows, at the size `layout` gives it. Not a cached view:
/// the popovers open inside cached views (the cards, the rows, the drawer, the sheet), and gpui
/// replays a cached view drawn in a deferred draw of a cached view from the ranges of an older
/// frame, which panics once what is drawn before it changed.
pub fn sized_panel<V: Render>(panel: &Entity<V>, layout: StyleRefinement) -> Div {
    let mut holder = div().child(panel.clone());
    *holder.style() = layout;
    holder
}

/// Brings `surface` in as the popover opens, over [`OVERLAY`] on the design's curve. `name`
/// tells one popover from another, and each opening is its own number, so that each plays it.
pub fn enter(surface: Div, name: &'static str, opening: u64) -> AnimationElement<Div> {
    surface.with_animation(
        ElementId::NamedInteger(name.into(), opening),
        Animation::new(OVERLAY).with_easing(|progress| EASE.sample(progress)),
        |surface, delta| {
            surface
                .relative()
                .top(px(-ENTER_OFFSET * (1. - delta)))
                .opacity(delta)
                .shadow(popover_shadow(delta))
        },
    )
}

/// Takes `surface` away as the popover closes, fading and going back up into what opened it,
/// over [`QUICK`] on the design's curve: leaving is quicker than coming in. `name` and
/// `opening` key it as they key [`enter`].
pub fn leave(surface: Div, name: &'static str, opening: u64) -> AnimationElement<Div> {
    surface.with_animation(
        ElementId::NamedInteger(name.into(), opening),
        Animation::new(QUICK).with_easing(|progress| EASE.sample(progress)),
        |surface, delta| {
            surface
                .relative()
                .top(px(-LEAVE_OFFSET * delta))
                .opacity(1. - delta)
                .shadow(popover_shadow(1. - delta))
        },
    )
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext as _, Context, IntoElement, Render, TestAppContext, Window, anchored, deferred,
    };

    use super::*;

    /// A panel that fills what holds it.
    struct Panel;

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            surface()
        }
    }

    /// A cached view, as the cards and the sheet are, with a popover open.
    struct Holder {
        panel: Entity<Panel>,
    }

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let layout = StyleRefinement::default().w(px(40.)).h(px(40.));
            div()
                .size_full()
                .child(deferred(anchored().child(sized_panel(&self.panel, layout))))
        }
    }

    /// Draws `marks` squares over the window before the holder, as the counter of frames does.
    struct Screen {
        marks: usize,
        holder: Entity<Holder>,
    }

    impl Render for Screen {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let marks = (0..self.marks).map(|_| div().absolute().size(px(4.)).bg(rgb(0xffffff)));
            div().size_full().children(marks).child(
                self.holder
                    .clone()
                    .cached(StyleRefinement::default().w(px(200.)).h(px(200.))),
            )
        }
    }

    #[test]
    fn a_panel_in_a_cached_view_draws_again_after_what_lies_before_it_shrank() {
        let mut cx = TestAppContext::single();
        let (window, cx) = cx.add_window_view(|_, cx| Screen {
            marks: 2,
            holder: cx.new(|cx| Holder {
                panel: cx.new(|_| Panel),
            }),
        });
        cx.run_until_parked();
        // One mark less, and the holder reuses its cache.
        window.update(cx, |window, cx| {
            window.marks = 1;
            cx.notify();
        });
        cx.run_until_parked();
        // The holder draws again; the panel did not change.
        let holder = window.read_with(cx, |window, _| window.holder.clone());
        holder.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
}
