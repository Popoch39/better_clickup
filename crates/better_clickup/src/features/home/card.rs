//! What every card of Home shares: a white panel with its heading over its body, whose place
//! holds while Home loads.

use std::time::Duration;

use gpui_kit::component::v_flex;
use gpui_kit::{
    Div, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px, rgb,
};

use crate::components::Shimmer;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_PANEL};
use crate::theme::palette::colors;
use crate::theme::typography::{TEXT_SIZE, Typography as _};

/// The space between the heading of a card and its body.
const GAP: f32 = 14.;
const PADDING_X: f32 = 20.;
const PADDING_Y: f32 = 18.;
const BORDER: f32 = 1.;
const TITLE_SIZE: f32 = 18.;
/// The height of a line of a note.
pub const NOTE_LINE_HEIGHT: f32 = 20.;
/// The width a shimmer is drawn for: about a column of the grid.
const SHIMMER_WIDTH: f32 = 320.;
/// How long after the one before each card rises in as Home shows.
pub const CARD_STAGGER: Duration = Duration::from_millis(40);
/// How long after the one before each Task of a card rises in, and how many come one after the
/// other: the Tasks past them come in with the last of those.
pub const ROW_STAGGER: Duration = Duration::from_millis(30);
pub const MAX_STAGGERED_ROWS: u32 = 8;

/// The height of a card whose heading is `heading_height` high, over a body `body_height` high.
pub fn card_height(heading_height: f32, body_height: f32) -> f32 {
    2. * (BORDER + PADDING_Y) + heading_height + GAP + body_height
}

/// The panel of a card, around its `heading` and its `body`, as large as the place the grid
/// gives it.
pub fn card_frame(heading: impl IntoElement, body: impl IntoElement) -> Div {
    v_flex()
        .size_full()
        .gap(px(GAP))
        .px(px(PADDING_X))
        .py(px(PADDING_Y))
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .rounded(px(RADIUS_PANEL))
        .overflow_hidden()
        .child(div().flex_none().child(heading))
        .child(v_flex().flex_1().min_h_0().child(body))
}

/// The title of a card.
pub fn card_title(title: &'static str) -> Div {
    div()
        .title_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .text_color(rgb(colors().ink))
        .child(title)
}

/// A block `height` high that stands for a Task while Home loads.
pub fn shimmer_block(height: f32) -> Shimmer {
    Shimmer::new(SHIMMER_WIDTH)
        .flex_none()
        .w_full()
        .h(px(height))
        .rounded(px(RADIUS_CARD))
}

/// A quiet line of a card, such as what it has none of.
pub fn card_note(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(TEXT_SIZE))
        .line_height(px(NOTE_LINE_HEIGHT))
        .text_color(rgb(colors().muted))
        .child(text.into())
}

/// The height of the note of a failed load: its reason, then what to do.
pub const FAILURE_HEIGHT: f32 = 2. * NOTE_LINE_HEIGHT;

/// Why the Tasks of a card could not load, and what brings them.
pub fn failure_note(message: SharedString) -> impl IntoElement {
    v_flex()
        .child(card_note(message).text_color(rgb(colors().danger)))
        .child(card_note("Home tries again as you come back to it."))
}

/// How long the Task at `place` in a card waits before it rises in.
pub fn row_delay(place: usize) -> Duration {
    let place = u32::try_from(place).unwrap_or(u32::MAX);
    ROW_STAGGER * place.min(MAX_STAGGERED_ROWS)
}
