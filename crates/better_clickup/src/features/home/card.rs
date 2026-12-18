//! What every card of Home shares: a white panel with its heading over its body, whose place
//! holds while Home loads. Each card is a view of its own, cached by Home: a Task easing under the
//! pointer draws that card again and nothing else.

use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, WeakEntity, Window, div, px, rgb,
};

use super::buckets::Buckets;
use super::task_row::ROW_HEIGHT;
use crate::components::Shimmer;
use crate::session::Session;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_PANEL};
use crate::theme::motion::rise_in_after;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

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
const CARD_STAGGER: Duration = Duration::from_millis(40);
/// How long after the one before each Task of a card rises in, and how many come one after the
/// other: the Tasks past them come in with the last of those.
const ROW_STAGGER: Duration = Duration::from_millis(30);
const MAX_STAGGERED_ROWS: u32 = 8;
/// How many Tasks stand in for those to come while Home loads.
pub const LOADING_TASKS: usize = 3;
/// Past this height, the Tasks of a list scroll inside the card.
pub const MAX_BODY_HEIGHT: f32 = 480.;

/// What sets a card of Home apart from the others: its heading and its body, how high they are,
/// and where it comes among the cards rising in.
pub trait CardContent: 'static {
    /// The height of the heading.
    const HEADING_HEIGHT: f32;
    /// How many columns of the grid the card spans, where the grid has as many.
    const SPAN: u16;
    /// Where the card comes among those rising in as Home shows, from 0 for the first.
    const PLACE: u32;
    /// The id of the rise of the card.
    const RISE_ID: &'static str;

    /// The height of the body with `buckets`, or while Home loads without.
    fn body_height(buckets: Option<&Buckets>) -> f32;

    /// The heading with `buckets`, or while Home loads without.
    fn heading(buckets: Option<&Buckets>) -> AnyElement;

    /// The body while Home loads, as high as the body it stands for.
    fn loading() -> AnyElement;

    /// The body with `buckets`; a click on a Task opens it through `session`.
    fn body(
        buckets: &Buckets,
        session: &WeakEntity<Session>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement;
}

/// A card of Home, showing what `C` draws of the buckets.
pub struct HomeCard<C> {
    /// The buckets shown; none while Home loads.
    buckets: Option<Rc<Buckets>>,
    session: WeakEntity<Session>,
    content: PhantomData<C>,
}

impl<C: CardContent> HomeCard<C> {
    pub fn new(session: WeakEntity<Session>) -> Self {
        Self {
            buckets: None,
            session,
            content: PhantomData,
        }
    }

    /// Shows `buckets`, or the shimmer of a load without.
    pub fn set_buckets(&mut self, buckets: Option<Rc<Buckets>>, cx: &mut Context<Self>) {
        self.buckets = buckets;
        cx.notify();
    }

    /// How many columns of a grid of `columns` the card spans.
    pub fn span(columns: u16) -> u16 {
        C::SPAN.min(columns)
    }

    /// How high the card asks to be with `buckets`, or while Home loads without: as high as its
    /// body.
    pub fn height(buckets: Option<&Buckets>) -> f32 {
        card_height(C::HEADING_HEIGHT, C::body_height(buckets))
    }

    /// Where the card lies in its row of a grid of `columns`: as many columns wide as it spans,
    /// as high as the row. A cached view is laid out from this style, not from its content.
    pub fn layout(columns: u16) -> StyleRefinement {
        StyleRefinement::default().col_span(Self::span(columns))
    }
}

impl<C: CardContent> Render for HomeCard<C> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buckets = self.buckets.as_deref();
        let body = match buckets {
            Some(buckets) => C::body(buckets, &self.session, window, cx),
            None => C::loading(),
        };
        let card = card_frame(C::heading(buckets), body).text_size(px(TEXT_SIZE));
        rise_in_after(card, C::RISE_ID, CARD_STAGGER * C::PLACE)
    }
}

/// The height of a card whose heading is `heading_height` high, over a body `body_height` high.
fn card_height(heading_height: f32, body_height: f32) -> f32 {
    2. * (BORDER + PADDING_Y) + heading_height + GAP + body_height
}

/// The panel of a card, around its `heading` and its `body`, as large as the place the grid
/// gives it.
fn card_frame(heading: impl IntoElement, body: impl IntoElement) -> Div {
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

/// How many Tasks a card lists, in a badge of `fill` written in `text`.
pub fn count_badge(count: usize, fill: u32, text: u32) -> Div {
    div()
        .flex_none()
        .px(px(9.))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(fill))
        .text_color(rgb(text))
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(SharedString::from(count.to_string()))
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

/// The height of a list of `count` Tasks `gap` apart, the first `first_height` high and the
/// others a row high, or of the note that there is none.
pub fn list_height(count: usize, first_height: f32, gap: f32) -> f32 {
    match count {
        0 => NOTE_LINE_HEIGHT,
        count => first_height + (count - 1) as f32 * (ROW_HEIGHT + gap),
    }
}

/// The Tasks to come while Home loads, `gap` apart, the first `first_height` high and the
/// others a row high: as high as [`list_height`] tells.
pub fn loading_list(first_height: f32, gap: f32) -> Div {
    v_flex()
        .gap(px(gap))
        .child(shimmer_block(first_height))
        .children((1..LOADING_TASKS).map(|_| shimmer_block(ROW_HEIGHT)))
}

/// The Tasks of a card, `gap` apart, scrolling inside it past its height.
pub fn task_list(
    id: impl Into<ElementId>,
    gap: f32,
    tasks: impl IntoIterator<Item = impl IntoElement>,
) -> AnyElement {
    div()
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .child(v_flex().gap(px(gap)).children(tasks))
        .into_any_element()
}

/// `task`, the Task `task_id` of the card `card`, rising in after the Task before it, at
/// `place` in the card.
pub fn rising_task(
    card: &str,
    task_id: &str,
    place: usize,
    task: impl IntoElement,
) -> impl IntoElement {
    rise_in_after(
        div().flex_none().child(task),
        ElementId::from(format!("{card}-in-{task_id}")),
        row_delay(place),
    )
}

/// How long the Task at `place` in a card waits before it rises in.
pub fn row_delay(place: usize) -> Duration {
    let place = u32::try_from(place).unwrap_or(u32::MAX);
    ROW_STAGGER * place.min(MAX_STAGGERED_ROWS)
}
