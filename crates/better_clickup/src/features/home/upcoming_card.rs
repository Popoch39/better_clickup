//! The Upcoming card of Home: the seven days after today as a strip of columns, each with the
//! Tasks assigned to the Authorized User due that day, the most urgent first. A view of its own,
//! cached by Home: a Task easing under the pointer draws this card again and nothing else.

use clickup::AssignedTask;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, WeakEntity, Window, div, px, relative, rgb,
};

use super::buckets::{Buckets, UpcomingDay};
use super::card::{
    CARD_STAGGER, NOTE_LINE_HEIGHT, card_frame, card_height, card_note, card_title, row_delay,
    shimmer_block,
};
use super::load::HomeLoad;
use super::opening::open_handler;
use crate::components::PointerState;
use crate::session::Session;
use crate::theme::metrics::{RADIUS_CARD, RADIUS_ROW};
use crate::theme::motion::{ease_control, rise_in_after};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// The height of the heading, as high as its title.
const HEADING_HEIGHT: f32 = 24.;
/// How many days the strip shows.
const DAYS: u16 = 7;
/// The space between the days, and between the head of a day and its Tasks.
const DAY_GAP: f32 = 8.;
const DAY_PADDING: f32 = 10.;
/// The head of a day: its weekday beside its day of the month, in a circle this wide.
const DAY_HEAD_HEIGHT: f32 = 26.;
const DAY_NUMBER_SIZE: f32 = 13.;
/// The strip is at least this high, as the design draws it, and scrolls past the most.
const MIN_STRIP_HEIGHT: f32 = 190.;
const MAX_STRIP_HEIGHT: f32 = 480.;
/// A Task of a day: its custom id over its name on two lines at most, in a box this high.
const ITEM_HEIGHT: f32 = 66.;
const ITEM_PADDING: f32 = 8.;
const ITEM_ID_SIZE: f32 = 11.;
const ITEM_ID_LINE_HEIGHT: f32 = 14.;
const ITEM_NAME_LINE_HEIGHT: f32 = 16.;
const ITEM_NAME_LINES: usize = 2;
/// How far a Task of a day rises under the pointer.
const ITEM_LIFT: f32 = 1.;
/// The height of the note that a day has nothing due.
const EMPTY_DAY_HEIGHT: f32 = 16.;
/// How many columns of the grid the card spans, as the design lays it out.
const SPAN: u16 = 2;
/// The card is the third of the grid to rise in, after Today and Overdue.
const PLACE: u32 = 2;

pub struct UpcomingCard {
    load: HomeLoad,
    session: WeakEntity<Session>,
}

impl UpcomingCard {
    pub fn new(session: WeakEntity<Session>) -> Self {
        Self {
            load: HomeLoad::Loading,
            session,
        }
    }

    pub fn set_load(&mut self, load: HomeLoad, cx: &mut Context<Self>) {
        self.load = load;
        cx.notify();
    }

    /// Where the card lies in a grid of `columns` with `load`: two columns wide where there are
    /// two, as high as its fullest day up to a bound. A cached view is laid out from this style,
    /// not from its content.
    pub fn layout(load: &HomeLoad, columns: u16) -> StyleRefinement {
        StyleRefinement::default()
            .col_span(SPAN.min(columns))
            .h(px(card_height(HEADING_HEIGHT, body_height(load))))
    }

    fn heading(&self) -> AnyElement {
        let summary = match &self.load {
            HomeLoad::Loaded(buckets) => summary(buckets.upcoming_count()),
            HomeLoad::Loading | HomeLoad::Failed(_) => "Next 7 days".into(),
        };
        h_flex()
            .h(px(HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("Upcoming").flex_1())
            .child(
                div()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(rgb(colors().muted))
                    .child(summary),
            )
            .into_any_element()
    }

    fn body(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        match &self.load {
            HomeLoad::Loading => strip((0..DAYS).map(|_| loading_day())).into_any_element(),
            HomeLoad::Failed(_) => {
                card_note("The Tasks due this week could not load.").into_any_element()
            }
            HomeLoad::Loaded(buckets) => strip(
                buckets
                    .upcoming
                    .iter()
                    .enumerate()
                    .map(|(place, day)| self.day(place, day, window, cx)),
            )
            .into_any_element(),
        }
    }

    /// The column of `day`, the `place`th of the strip: its head over its Tasks, which rise in
    /// after those of the day before.
    fn day(&self, place: usize, day: &UpcomingDay, window: &mut Window, cx: &mut App) -> Div {
        let column = day_column(("upcoming-day", place)).child(day_head(day));
        if day.tasks.is_empty() {
            return column.child(
                div()
                    .h(px(EMPTY_DAY_HEIGHT))
                    .text_size(px(SMALL_TEXT_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(colors().muted))
                    .child("Nothing due"),
            );
        }
        column.children(day.tasks.iter().map(|task| {
            rise_in_after(
                self.item(task, window, cx),
                ElementId::from(format!("upcoming-in-{}", task.id)),
                row_delay(place),
            )
        }))
    }

    /// `task` in its day: its custom id over its name. Its edge darkens and it rises a pixel
    /// under the pointer, and it opens the Task.
    fn item(&self, task: &AssignedTask, window: &mut Window, cx: &mut App) -> Div {
        let id = ElementId::from(format!("upcoming-item-{}", task.id));
        let pointer = PointerState::track(&id, window, cx);
        let hovered = pointer.hovered(cx) && !pointer.pressed(cx);
        let edge_target: Hsla = if pointer.hovered(cx) {
            rgb(colors().border_strong).into()
        } else {
            rgb(colors().border).into()
        };
        let edge = ease_control((id.clone(), "edge"), edge_target, window, cx);
        let lift = ease_control(
            (id.clone(), "lift"),
            f32::from(u8::from(hovered)),
            window,
            cx,
        );
        let custom_id = task.custom_id.clone().map(|custom_id| {
            div()
                .data_font()
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(ITEM_ID_SIZE))
                .line_height(px(ITEM_ID_LINE_HEIGHT))
                .text_color(rgb(colors().muted))
                .mb(px(2.))
                .child(custom_id)
        });
        let surface = pointer
            .attach(div().id(id))
            .relative()
            .top(px(-ITEM_LIFT * lift))
            .size_full()
            .p(px(ITEM_PADDING))
            .rounded(px(RADIUS_ROW))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(edge)
            .overflow_hidden()
            .cursor_pointer()
            .on_click(open_handler(&self.session, task))
            .children(custom_id)
            .child(
                div()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(ITEM_NAME_LINE_HEIGHT))
                    .text_color(rgb(colors().ink))
                    .line_clamp(ITEM_NAME_LINES)
                    .child(SharedString::from(task.name.clone())),
            );
        div().flex_none().h(px(ITEM_HEIGHT)).child(surface)
    }
}

/// "Next 7 days · 4 tasks".
fn summary(count: usize) -> SharedString {
    let unit = if count == 1 { "task" } else { "tasks" };
    format!("Next 7 days \u{b7} {count} {unit}").into()
}

/// The height of the body of the card with `load`.
fn body_height(load: &HomeLoad) -> f32 {
    match load {
        HomeLoad::Loading => MIN_STRIP_HEIGHT,
        HomeLoad::Loaded(buckets) => strip_height(buckets),
        HomeLoad::Failed(_) => NOTE_LINE_HEIGHT,
    }
}

/// As high as the fullest of the days of `buckets`, between the bounds of the strip.
fn strip_height(buckets: &Buckets) -> f32 {
    let fullest = buckets
        .upcoming
        .iter()
        .map(|day| day.tasks.len())
        .max()
        .unwrap_or(0);
    let tasks = if fullest == 0 {
        EMPTY_DAY_HEIGHT
    } else {
        fullest as f32 * ITEM_HEIGHT + (fullest - 1) as f32 * DAY_GAP
    };
    let height = 2. * DAY_PADDING + DAY_HEAD_HEIGHT + DAY_GAP + tasks;
    height.clamp(MIN_STRIP_HEIGHT, MAX_STRIP_HEIGHT)
}

/// The days side by side, as high as the body of the card.
fn strip(days: impl IntoIterator<Item = Div>) -> Div {
    div()
        .grid()
        .grid_cols(DAYS)
        .gap(px(DAY_GAP))
        .size_full()
        .children(days)
}

/// The column of a day, as high as the strip; its Tasks scroll past it.
fn day_column(id: impl Into<ElementId>) -> Div {
    v_flex()
        .min_w_0()
        .h_full()
        .rounded(px(RADIUS_CARD))
        .bg(rgb(colors().well))
        .child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .p(px(DAY_PADDING))
                .flex()
                .flex_col()
                .gap(px(DAY_GAP)),
        )
}

/// The weekday of `day` beside its day of the month.
fn day_head(day: &UpcomingDay) -> impl IntoElement {
    h_flex()
        .flex_none()
        .h(px(DAY_HEAD_HEIGHT))
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(colors().muted))
                .child(day.weekday.clone()),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(DAY_HEAD_HEIGHT))
                .rounded_full()
                .bg(rgb(colors().surface))
                .data_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(DAY_NUMBER_SIZE))
                .text_color(rgb(colors().ink))
                .child(day.day_number.clone()),
        )
}

/// A day to come, while Home loads.
fn loading_day() -> Div {
    v_flex()
        .min_w_0()
        .h_full()
        .gap(px(DAY_GAP))
        .p(px(DAY_PADDING))
        .rounded(px(RADIUS_CARD))
        .bg(rgb(colors().well))
        .child(
            shimmer_block(DAY_HEAD_HEIGHT)
                .w(relative(0.6))
                .rounded_full(),
        )
        .child(shimmer_block(ITEM_HEIGHT).rounded(px(RADIUS_ROW)))
}

impl Render for UpcomingCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = card_frame(self.heading(), self.body(window, cx)).text_size(px(TEXT_SIZE));
        rise_in_after(card, "upcoming-card-in", CARD_STAGGER * PLACE)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::TestAppContext;
    use jiff::civil::date;

    use super::*;
    use crate::features::home::buckets::HomeTasks;
    use crate::features::home::buckets::tests::{TODAY, at, due, page, task};

    /// Buckets with `count` Tasks due on the first upcoming day, and one on the third.
    fn upcoming_buckets(count: usize) -> Rc<Buckets> {
        let mut tasks: Vec<AssignedTask> = (0..count)
            .map(|place| due(task(&place.to_string()), at(date(2026, 12, 11), 9, 0)))
            .collect();
        let mut third = due(task("third"), at(date(2026, 12, 13), 9, 0));
        third.custom_id = Some("NW-142".to_owned());
        tasks.push(third);
        Rc::new(HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY))
    }

    #[test]
    fn the_card_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) = cx.add_window_view(|_, _| UpcomingCard::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for load in [
            HomeLoad::Loaded(upcoming_buckets(3)),
            HomeLoad::Loaded(Rc::default()),
            HomeLoad::Failed("ClickUp could not be reached.".into()),
        ] {
            card.update(cx, |card, cx| card.set_load(load, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn the_strip_grows_with_its_fullest_day() {
        let one = body_height(&HomeLoad::Loaded(upcoming_buckets(1)));
        let five = body_height(&HomeLoad::Loaded(upcoming_buckets(5)));

        assert!(one < five, "{one} {five}");
    }

    #[test]
    fn the_card_keeps_its_place_while_home_loads() {
        assert_eq!(
            body_height(&HomeLoad::Loading),
            body_height(&HomeLoad::Loaded(upcoming_buckets(1)))
        );
    }

    #[test]
    fn the_heading_counts_the_tasks_of_the_seven_days() {
        assert_eq!(summary(1).as_ref(), "Next 7 days \u{b7} 1 task");
        assert_eq!(summary(4).as_ref(), "Next 7 days \u{b7} 4 tasks");
    }
}
