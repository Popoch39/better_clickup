//! The ink panel beside the sign-in form: the construction of the mark of the app, its lines drawing
//! in as the mark builds in over them, and what the app is for. A view of its own, which the
//! sign-in screen caches: its entrance draws the panel again, not the form.

mod figure;

use std::time::Duration;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Context, Div, FontWeight, IntoElement, ParentElement as _, Render, StyleRefinement,
    Styled as _, Window, div, px, relative, rgb,
};

use self::figure::{ConstructionFigure, SCALE};
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::{Entrance, enter};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// How much wider the panel grows than the form.
const GROW: f32 = 1.25;
const PADDING: f32 = 40.;
const GAP: f32 = 32.;
const PITCH_MAX_WIDTH: f32 = 440.;
const PITCH_SIZE: f32 = 30.;
const PITCH_LINE_HEIGHT: f32 = 1.15;
const PITCH_GAP: f32 = 12.;
const CAPTION_LINE_HEIGHT: f32 = 1.5;
/// The number of the figure, in the data face.
const FIGURE_NUMBER_SIZE: f32 = 11.;

/// The title of the figure rises in with the form's brand, the pitch a beat later.
const RISE: f32 = 14.;
const RISE_DURATION: Duration = Duration::from_millis(320);
const PITCH_DELAY_MS: u64 = 80;

pub(super) struct Showcase;

impl Showcase {
    pub(super) fn new(_: &mut Context<Self>) -> Self {
        Self
    }

    /// Where the panel lies on the screen: a larger share of its width than the form, as high as
    /// it is. A cached view is laid out from this style, not from its content.
    pub(super) fn layout() -> StyleRefinement {
        let mut style = StyleRefinement::default().flex_1().min_w_0().h_full();
        style.flex_grow = Some(GROW);
        style
    }
}

impl Render for Showcase {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .justify_between()
            .gap(px(GAP))
            .p(px(PADDING))
            .overflow_hidden()
            .rounded(px(RADIUS_PANEL))
            .bg(rgb(colors().ink_panel))
            .text_color(rgb(colors().on_ink_panel))
            .child(enter(
                figure_title(),
                "showcase-figure-title",
                Entrance::rise(RISE, RISE_DURATION, 0),
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ConstructionFigure),
            )
            .child(enter(
                pitch(),
                "showcase-pitch",
                Entrance::rise(RISE, RISE_DURATION, PITCH_DELAY_MS),
            ))
    }
}

/// The number of the figure and what it shows, at its scale.
fn figure_title() -> Div {
    h_flex()
        .justify_between()
        .items_center()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().on_ink_muted))
        .child(
            div()
                .data_font()
                .text_size(px(FIGURE_NUMBER_SIZE))
                .child("FIG.01"),
        )
        .child(format!("Construction, 1 : {SCALE}"))
}

/// What the app is for, over what the mark is.
fn pitch() -> Div {
    let line = div()
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(PITCH_SIZE))
        .line_height(relative(PITCH_LINE_HEIGHT))
        .child("Your ClickUp boards, at the speed of a native app.");
    let caption = div()
        .line_height(relative(CAPTION_LINE_HEIGHT))
        .text_color(rgb(colors().on_ink_muted))
        .child("Four capsules of flat ink rise into a lowercase b. Where two cross, they print a third.");
    v_flex()
        .gap(px(PITCH_GAP))
        .max_w(px(PITCH_MAX_WIDTH))
        .child(line)
        .child(caption)
}
