//! The No due date card of Home: how many Tasks assigned to the Authorized User are due on no
//! date, then the few of them updated most recently, the most recent first. It holds the place
//! the design gives its Inbox card.

use std::time::SystemTime;

use clickup::AssignedTask;
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, WeakEntity,
    Window, px, rgb, transparent_black,
};

use super::buckets::{Buckets, NoDueDate};
use super::card::{
    CardContent, LOADING_TASKS, card_note, card_title, count_badge, list_height, loading_list,
    rising_task, task_list,
};
use super::opening::open_handler;
use super::task_row::{ROW_HEIGHT, task_row};
use crate::components::Pill;
use crate::format::relative_time;
use crate::session::Session;
use crate::theme::palette::colors;

/// The space between the Tasks: the design lists them closer than on Today.
const LIST_GAP: f32 = 2.;

/// The card of the Tasks due on no date, one column wide and the fourth to rise in, after Today,
/// Overdue and Upcoming.
pub struct NoDueDateCard;

impl CardContent for NoDueDateCard {
    /// As high as its count.
    const HEADING_HEIGHT: f32 = 24.;
    const SPAN: u16 = 1;
    const PLACE: u32 = 3;
    const RISE_ID: &'static str = "no-due-date-card-in";

    fn body_height(buckets: Option<&Buckets>) -> f32 {
        let count = buckets.map_or(LOADING_TASKS, |buckets| buckets.no_due_date.latest.len());
        list_height(count, ROW_HEIGHT, LIST_GAP)
    }

    fn heading(buckets: Option<&Buckets>) -> AnyElement {
        // The dark badge the design gives its Inbox card.
        let count = buckets
            .map(|buckets| count_badge(buckets.no_due_date.count, colors().ink, colors().on_ink));
        h_flex()
            .h(px(Self::HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("No due date"))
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
        if buckets.no_due_date.latest.is_empty() {
            return card_note("Every Task has a Due date").into_any_element();
        }
        tasks(&buckets.no_due_date, session)
    }
}

/// The Tasks updated most recently, each rising in after the one before.
fn tasks(no_due_date: &NoDueDate, session: &WeakEntity<Session>) -> AnyElement {
    let now = SystemTime::now();
    let rows = no_due_date.latest.iter().enumerate().map(|(place, task)| {
        let row = task_row(
            format!("no-due-date-row-{}", task.id),
            task,
            updated_pill(task, now),
        )
        .on_click(open_handler(session, task));
        rising_task("no-due-date", &task.id, place, row)
    });
    task_list("no-due-date-tasks", LIST_GAP, rows)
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

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use clickup::Priority;
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::features::home::buckets::HomeTasks;
    use crate::features::home::buckets::tests::{TODAY, at, page, task};
    use crate::features::home::card::HomeCard;

    /// Buckets with two Tasks due on no date, one of them updated today.
    fn undated_buckets() -> Rc<Buckets> {
        let mut updated = task("a");
        updated.custom_id = Some("NW-160".to_owned());
        updated.updated_at = Some(at(TODAY, 9, 0));
        updated.priority = Some(Priority::Urgent);
        let tasks = vec![updated, task("b")];
        Rc::new(HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY))
    }

    #[test]
    fn the_card_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) =
            cx.add_window_view(|_, _| HomeCard::<NoDueDateCard>::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for buckets in [Some(undated_buckets()), Some(Rc::default()), None] {
            card.update(cx, |card, cx| card.set_buckets(buckets, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn a_row_shows_the_priority_of_its_task() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) =
            cx.add_window_view(|_, _| HomeCard::<NoDueDateCard>::new(WeakEntity::new_invalid()));

        card.update(cx, |card, cx| card.set_buckets(Some(undated_buckets()), cx));
        cx.run_until_parked();

        assert!(cx.debug_bounds("home-priority-a").is_some());
    }

    #[test]
    fn the_card_grows_with_its_tasks() {
        let none = NoDueDateCard::body_height(Some(&Buckets::default()));
        let two = NoDueDateCard::body_height(Some(&undated_buckets()));

        assert!(none < two, "{none} {two}");
    }
}
