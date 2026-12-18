//! The Today card of Home: how many Tasks assigned to the Authorized User are due today, then
//! those Tasks, the most urgent first.

use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, Styled as _, WeakEntity, Window,
    px, rgb,
};

use super::buckets::{Buckets, TodayTask};
use super::card::{
    CardContent, LOADING_TASKS, MAX_BODY_HEIGHT, card_note, card_title, count_badge, list_height,
    loading_list, rising_task, task_list,
};
use super::opening::open_handler;
use super::task_row::{ROW_HEIGHT, priority_slot, task_row};
use crate::components::Pill;
use crate::session::Session;
use crate::theme::palette::colors;

/// The space between the Tasks.
const LIST_GAP: f32 = 4.;

/// The card of the Tasks due today, two columns wide and the first to rise in.
pub struct TodayCard;

impl CardContent for TodayCard {
    /// As high as its title.
    const HEADING_HEIGHT: f32 = 24.;
    const SPAN: u16 = 2;
    const PLACE: u32 = 0;
    const RISE_ID: &'static str = "today-card-in";

    fn body_height(buckets: Option<&Buckets>) -> f32 {
        let count = buckets.map_or(LOADING_TASKS, |buckets| buckets.today.len());
        list_height(count, ROW_HEIGHT, LIST_GAP).min(MAX_BODY_HEIGHT)
    }

    fn heading(buckets: Option<&Buckets>) -> AnyElement {
        let count = buckets
            .map(|buckets| count_badge(buckets.today.len(), colors().accent, colors().on_accent));
        h_flex()
            .h(px(Self::HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("Today"))
            .children(count)
            .into_any_element()
    }

    fn loading() -> AnyElement {
        loading_list(ROW_HEIGHT, LIST_GAP).into_any_element()
    }

    fn body(
        buckets: &Buckets,
        session: &WeakEntity<Session>,
        _: &mut Window,
        _: &mut App,
    ) -> AnyElement {
        if buckets.today.is_empty() {
            return card_note("Nothing due today").into_any_element();
        }
        tasks(&buckets.today, session)
    }
}

/// The Tasks due today, each rising in after the one before.
fn tasks(today: &[TodayTask], session: &WeakEntity<Session>) -> AnyElement {
    let rows = today.iter().enumerate().map(|(place, today)| {
        let task = &today.task;
        let row = task_row(format!("today-row-{}", task.id), task, due_pill(today))
            .child(priority_slot(task.priority))
            .on_click(open_handler(session, task));
        rising_task("today", &task.id, place, row)
    });
    task_list("today-tasks", LIST_GAP, rows)
}

/// The chip of a Task due today: its time, or "Today", in the tone of a date soon.
fn due_pill(today: &TodayTask) -> Pill {
    Pill::new(today.due_label.clone())
        .bg(rgb(colors().due_soon))
        .text_color(rgb(colors().due_soon_text))
        .font_weight(FontWeight::MEDIUM)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::home::buckets::HomeTasks;
    use crate::features::home::buckets::tests::{TODAY, at, due, page, task};
    use crate::features::home::card::HomeCard;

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
        let (card, cx) =
            cx.add_window_view(|_, _| HomeCard::<TodayCard>::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for buckets in [Some(today_buckets(3)), Some(Rc::default()), None] {
            card.update(cx, |card, cx| card.set_buckets(buckets, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn the_card_grows_with_its_tasks() {
        let none = TodayCard::body_height(Some(&today_buckets(0)));
        let three = TodayCard::body_height(Some(&today_buckets(3)));

        assert!(none < three, "{none} {three}");
    }

    #[test]
    fn the_card_keeps_its_place_while_home_loads() {
        assert_eq!(
            TodayCard::body_height(None),
            TodayCard::body_height(Some(&today_buckets(3)))
        );
    }
}
