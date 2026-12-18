//! The No due date card of Home: how many Tasks assigned to the Authorized User are due on no
//! date, then the few of them updated most recently, the most recent first. It holds the place
//! the design gives its Inbox card. A view of its own, cached by Home: a Task easing under the
//! pointer draws this card again and nothing else.

use std::time::SystemTime;

use clickup::AssignedTask;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, StyleRefinement, Styled as _, WeakEntity, Window, div, px, rgb,
    transparent_black,
};

use super::buckets::NoDueDate;
use super::card::{
    CARD_STAGGER, FAILURE_HEIGHT, NOTE_LINE_HEIGHT, card_frame, card_height, card_note, card_title,
    failure_note, row_delay, shimmer_block,
};
use super::load::HomeLoad;
use super::opening::open_handler;
use super::task_row::{ROW_HEIGHT, task_row};
use crate::components::Pill;
use crate::format::relative_time;
use crate::session::Session;
use crate::theme::motion::rise_in_after;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// The height of the heading, as high as its count.
const HEADING_HEIGHT: f32 = 24.;
/// The space between the Tasks: the design lists them closer than on Today.
const LIST_GAP: f32 = 2.;
/// How many Tasks stand in for those to come while Home loads.
const LOADING_TASKS: usize = 3;
/// The card is the fourth of the grid to rise in, after Today, Overdue and Upcoming.
const PLACE: u32 = 3;

pub struct NoDueDateCard {
    load: HomeLoad,
    session: WeakEntity<Session>,
}

impl NoDueDateCard {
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

    /// Where the card lies in the grid with `load`: one column wide, as high as its Tasks. A
    /// cached view is laid out from this style, not from its content.
    pub fn layout(load: &HomeLoad) -> StyleRefinement {
        StyleRefinement::default()
            .col_span(1)
            .h(px(card_height(HEADING_HEIGHT, body_height(load))))
    }

    fn heading(&self) -> AnyElement {
        let count = match &self.load {
            HomeLoad::Loaded(buckets) => Some(count_badge(buckets.no_due_date.count)),
            HomeLoad::Loading | HomeLoad::Failed(_) => None,
        };
        h_flex()
            .h(px(HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("No due date"))
            .children(count)
            .into_any_element()
    }

    fn body(&self) -> AnyElement {
        match &self.load {
            HomeLoad::Loading => loading().into_any_element(),
            HomeLoad::Failed(message) => failure_note(message.clone()).into_any_element(),
            HomeLoad::Loaded(buckets) if buckets.no_due_date.latest.is_empty() => {
                card_note("Every Task has a Due date").into_any_element()
            }
            HomeLoad::Loaded(buckets) => self.tasks(&buckets.no_due_date).into_any_element(),
        }
    }

    /// The Tasks updated most recently, each rising in after the one before.
    fn tasks(&self, no_due_date: &NoDueDate) -> impl IntoElement {
        let now = SystemTime::now();
        let tasks = no_due_date.latest.iter().enumerate().map(|(place, task)| {
            let row = task_row(
                format!("no-due-date-row-{}", task.id),
                task,
                updated_pill(task, now),
            )
            .on_click(open_handler(&self.session, task));
            rise_in_after(
                div().flex_none().child(row),
                ElementId::from(format!("no-due-date-in-{}", task.id)),
                row_delay(place),
            )
        });
        v_flex().gap(px(LIST_GAP)).children(tasks)
    }
}

/// The height of the body of the card with `load`.
fn body_height(load: &HomeLoad) -> f32 {
    match load {
        HomeLoad::Loading => tasks_height(LOADING_TASKS),
        HomeLoad::Loaded(buckets) => tasks_height(buckets.no_due_date.latest.len()),
        HomeLoad::Failed(_) => FAILURE_HEIGHT,
    }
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

/// How many Tasks are due on no date, in the dark badge the design gives its Inbox card.
fn count_badge(count: usize) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(9.))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(colors().ink))
        .text_color(rgb(colors().on_ink))
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(SMALL_TEXT_SIZE))
        .child(count.to_string())
}

/// When `task` last changed, as `now` sees it: "2h ago", quiet as the times of the design's
/// Inbox. Empty for a Task never updated.
fn updated_pill(task: &AssignedTask, now: SystemTime) -> Pill {
    let label: SharedString = task
        .updated_at
        .and_then(|updated_at| now.duration_since(updated_at).ok())
        .map(relative_time)
        .unwrap_or_default()
        .into();
    Pill::new(label)
        .bg(transparent_black())
        .text_color(rgb(colors().muted))
}

impl Render for NoDueDateCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let card = card_frame(self.heading(), self.body()).text_size(px(TEXT_SIZE));
        rise_in_after(card, "no-due-date-card-in", CARD_STAGGER * PLACE)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::home::buckets::tests::{TODAY, at, page, task};
    use crate::features::home::buckets::{Buckets, HomeTasks};

    /// Buckets with two Tasks due on no date, one of them updated today.
    fn undated_buckets() -> Rc<Buckets> {
        let mut updated = task("a");
        updated.custom_id = Some("NW-160".to_owned());
        updated.updated_at = Some(at(TODAY, 9, 0));
        let tasks = vec![updated, task("b")];
        Rc::new(HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY))
    }

    #[test]
    fn the_card_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) = cx.add_window_view(|_, _| NoDueDateCard::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for load in [
            HomeLoad::Loaded(undated_buckets()),
            HomeLoad::Loaded(Rc::default()),
            HomeLoad::Failed("ClickUp could not be reached.".into()),
        ] {
            card.update(cx, |card, cx| card.set_load(load, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn the_card_grows_with_its_tasks() {
        let none = body_height(&HomeLoad::Loaded(Rc::default()));
        let two = body_height(&HomeLoad::Loaded(undated_buckets()));

        assert!(none < two, "{none} {two}");
    }
}
