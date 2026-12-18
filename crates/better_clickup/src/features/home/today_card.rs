//! The Today card of Home: how many Tasks assigned to the Authorized User are due today, then
//! those Tasks, the most urgent first. A view of its own, cached by Home: a Task easing under the
//! pointer draws this card again and nothing else.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, WeakEntity, Window, div, px, rgb,
};

use super::buckets::TodayTask;
use super::card::{
    NOTE_LINE_HEIGHT, card_frame, card_height, card_note, card_title, row_delay, shimmer_block,
};
use super::load::HomeLoad;
use super::opening::open_handler;
use super::task_row::{ROW_HEIGHT, priority_slot, task_row};
use crate::components::Pill;
use crate::session::Session;
use crate::theme::motion::{rise_in, rise_in_after};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// The height of the heading, as high as its title.
const HEADING_HEIGHT: f32 = 24.;
/// The space between the Tasks.
const LIST_GAP: f32 = 4.;
/// How many Tasks stand in for those to come while Home loads.
const LOADING_TASKS: usize = 3;
/// Past this height, the Tasks scroll inside the card.
const MAX_BODY_HEIGHT: f32 = 480.;
/// How many columns of the grid the card spans, as the design lays it out.
const SPAN: u16 = 2;

pub struct TodayCard {
    load: HomeLoad,
    session: WeakEntity<Session>,
}

impl TodayCard {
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
    /// two, as high as its Tasks up to a bound. A cached view is laid out from this style, not
    /// from its content.
    pub fn layout(load: &HomeLoad, columns: u16) -> StyleRefinement {
        StyleRefinement::default()
            .col_span(SPAN.min(columns))
            .h(px(card_height(HEADING_HEIGHT, body_height(load))))
    }

    fn heading(&self) -> AnyElement {
        let count = match &self.load {
            HomeLoad::Loaded(buckets) => Some(count_badge(buckets.today.len())),
            HomeLoad::Loading | HomeLoad::Failed(_) => None,
        };
        h_flex()
            .h(px(HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("Today"))
            .children(count)
            .into_any_element()
    }

    fn body(&self) -> AnyElement {
        match &self.load {
            HomeLoad::Loading => loading().into_any_element(),
            HomeLoad::Failed(_) => {
                card_note("The Tasks due today could not load.").into_any_element()
            }
            HomeLoad::Loaded(buckets) if buckets.today.is_empty() => {
                card_note("Nothing due today").into_any_element()
            }
            HomeLoad::Loaded(buckets) => self.tasks(&buckets.today),
        }
    }

    /// The Tasks due today, each rising in after the one before.
    fn tasks(&self, today: &[TodayTask]) -> AnyElement {
        let rows = today.iter().enumerate().map(|(place, today)| {
            let task = &today.task;
            let row = task_row(format!("today-row-{}", task.id), task, due_pill(today))
                .child(priority_slot(task.priority))
                .on_click(open_handler(&self.session, task));
            rise_in_after(
                div().flex_none().child(row),
                ElementId::from(format!("today-in-{}", task.id)),
                row_delay(place),
            )
        });
        div()
            .id("today-tasks")
            .size_full()
            .overflow_y_scroll()
            .child(v_flex().gap(px(LIST_GAP)).children(rows))
            .into_any_element()
    }
}

/// The height of the body of the card with `load`.
fn body_height(load: &HomeLoad) -> f32 {
    let height = match load {
        HomeLoad::Loading => tasks_height(LOADING_TASKS),
        HomeLoad::Loaded(buckets) => tasks_height(buckets.today.len()),
        HomeLoad::Failed(_) => NOTE_LINE_HEIGHT,
    };
    height.min(MAX_BODY_HEIGHT)
}

/// The height of `count` Tasks, or of the note that there is none.
fn tasks_height(count: usize) -> f32 {
    match count {
        0 => NOTE_LINE_HEIGHT,
        count => count as f32 * ROW_HEIGHT + (count - 1) as f32 * LIST_GAP,
    }
}

/// The Tasks to come, while Home loads.
fn loading() -> impl IntoElement {
    v_flex()
        .gap(px(LIST_GAP))
        .children((0..LOADING_TASKS).map(|_| shimmer_block(ROW_HEIGHT)))
}

/// How many Tasks are due today, on the accent.
fn count_badge(count: usize) -> impl IntoElement {
    div()
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .px(px(9.))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(colors().accent))
        .text_color(rgb(colors().on_accent))
        .child(SharedString::from(count.to_string()))
}

/// The chip of a Task due today: its time, or "Today", in the tone of a date soon.
fn due_pill(today: &TodayTask) -> Pill {
    Pill::new(today.due_label.clone())
        .bg(rgb(colors().due_soon))
        .text_color(rgb(colors().due_soon_text))
        .font_weight(FontWeight::MEDIUM)
}

impl Render for TodayCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let card = card_frame(self.heading(), self.body()).text_size(px(TEXT_SIZE));
        // The first card of the grid: it rises in first.
        rise_in(card, "today-card-in")
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::home::buckets::tests::{TODAY, at, due, page, task};
    use crate::features::home::buckets::{Buckets, HomeTasks};

    fn today_buckets(count: usize) -> Rc<Buckets> {
        let tasks = (0..count)
            .map(|place| due(task(&place.to_string()), at(TODAY, 9, 0)))
            .collect();
        Rc::new(HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY))
    }

    #[test]
    fn the_card_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) = cx.add_window_view(|_, _| TodayCard::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for load in [
            HomeLoad::Loaded(today_buckets(3)),
            HomeLoad::Loaded(Rc::default()),
            HomeLoad::Failed("ClickUp could not be reached.".into()),
        ] {
            card.update(cx, |card, cx| card.set_load(load, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn the_card_grows_with_its_tasks() {
        let none = body_height(&HomeLoad::Loaded(today_buckets(0)));
        let three = body_height(&HomeLoad::Loaded(today_buckets(3)));

        assert!(none < three, "{none} {three}");
    }

    #[test]
    fn the_card_keeps_its_place_while_home_loads() {
        assert_eq!(
            body_height(&HomeLoad::Loading),
            body_height(&HomeLoad::Loaded(today_buckets(3)))
        );
    }
}
