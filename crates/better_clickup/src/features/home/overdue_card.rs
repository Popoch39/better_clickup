//! The Overdue card of Home: how many Tasks assigned to the Authorized User are past their Due
//! date, then those Tasks, the one due longest ago first and drawn as the highlighted card.

use clickup::AssignedTask;
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    Window, div, px, rgb,
};

use super::buckets::{Buckets, OverdueTask};
use super::card::{
    CardContent, LOADING_TASKS, MAX_BODY_HEIGHT, card_note, card_title, list_height, loading_list,
    rising_task, task_list,
};
use super::opening::open_handler;
use super::task_row::{parent_label, task_row};
use crate::components::{Avatar, Pill, PointerState};
use crate::features::board::priority_mark;
use crate::session::Session;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const COUNT_SIZE: f32 = 32.;
/// The highlighted card of the Task due longest ago, and its parts.
const HIGHLIGHT_HEIGHT: f32 = 108.;
const HIGHLIGHT_PADDING: f32 = 13.;
const HIGHLIGHT_NAME_SIZE: f32 = 15.;
const HIGHLIGHT_ID_ROW_HEIGHT: f32 = 16.;
const HIGHLIGHT_NAME_HEIGHT: f32 = 20.;
const HIGHLIGHT_DUE_ROW_HEIGHT: f32 = 24.;
const AVATAR_SIDE: f32 = 24.;
const AVATAR_RING: f32 = 2.;
/// The space between the Tasks.
const LIST_GAP: f32 = 4.;

/// The card of the overdue Tasks, one column wide and the second to rise in.
pub struct OverdueCard;

impl CardContent for OverdueCard {
    /// As high as its count.
    const HEADING_HEIGHT: f32 = 32.;
    const SPAN: u16 = 1;
    const PLACE: u32 = 1;
    const RISE_ID: &'static str = "overdue-card-in";

    fn body_height(buckets: Option<&Buckets>) -> f32 {
        let count = buckets.map_or(LOADING_TASKS, |buckets| buckets.overdue.len());
        list_height(count, HIGHLIGHT_HEIGHT, LIST_GAP).min(MAX_BODY_HEIGHT)
    }

    fn heading(buckets: Option<&Buckets>) -> AnyElement {
        let count = buckets.map(|buckets| overdue_count(buckets.overdue.len()));
        h_flex()
            .h(px(Self::HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("Overdue").flex_1())
            .children(count)
            .into_any_element()
    }

    fn loading() -> AnyElement {
        loading_list(HIGHLIGHT_HEIGHT, LIST_GAP).into_any_element()
    }

    fn body(
        buckets: &Buckets,
        session: &WeakEntity<Session>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        if buckets.overdue.is_empty() {
            return card_note("Nothing overdue").into_any_element();
        }
        tasks(&buckets.overdue, session, window, cx)
    }
}

/// How many Tasks are overdue, large, in the tone of a late date when there are any.
fn overdue_count(count: usize) -> impl IntoElement {
    let color = if count == 0 {
        colors().muted
    } else {
        colors().overdue_text
    };
    div()
        .data_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(COUNT_SIZE))
        .line_height(px(COUNT_SIZE))
        .text_color(rgb(color))
        .child(count.to_string())
}

/// The overdue Tasks, the first highlighted, each rising in after the one before.
fn tasks(
    overdue: &[OverdueTask],
    session: &WeakEntity<Session>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let tasks = overdue.iter().enumerate().map(|(place, overdue)| {
        let task = &overdue.task;
        let element = if place == 0 {
            highlighted(overdue, session, window, cx).into_any_element()
        } else {
            task_row(format!("overdue-row-{}", task.id), task, late_pill(overdue))
                .on_click(open_handler(session, task))
                .into_any_element()
        };
        rising_task("overdue", &task.id, place, element)
    });
    task_list("overdue-tasks", LIST_GAP, tasks)
}

/// The card of the Task due longest ago: its custom id and priority, its name, how late it is
/// and who it is assigned to. Its edge eases in under the pointer, and its fill darkens under a
/// press.
fn highlighted(
    overdue: &OverdueTask,
    session: &WeakEntity<Session>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let task = &overdue.task;
    let id = ElementId::from(format!("overdue-highlight-{}", task.id));
    let pointer = PointerState::track(&id, window, cx);
    let resting: Hsla = rgb(colors().overdue_card).into();
    let edge = pointer.eased_edge(
        &id,
        resting,
        rgb(colors().overdue_card_border).into(),
        window,
        cx,
    );
    let fill = pointer.eased_fill(&id, resting, rgb(colors().overdue).into(), window, cx);
    pointer
        .attach(div().id(id))
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(10.))
        .h(px(HIGHLIGHT_HEIGHT))
        .p(px(HIGHLIGHT_PADDING))
        .rounded(px(RADIUS_CARD))
        .bg(fill)
        .border_1()
        .border_color(edge)
        .cursor_pointer()
        .on_click(open_handler(session, task))
        .child(id_row(task))
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(HIGHLIGHT_NAME_SIZE))
                .line_height(px(HIGHLIGHT_NAME_HEIGHT))
                .child(SharedString::from(task.name.clone())),
        )
        .child(due_row(overdue))
}

/// The custom id of `task`, and its priority at the far end.
fn id_row(task: &AssignedTask) -> impl IntoElement {
    let custom_id = task.custom_id.clone().map(|custom_id| {
        div()
            .data_font()
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(colors().muted))
            .child(custom_id)
    });
    h_flex()
        .h(px(HIGHLIGHT_ID_ROW_HEIGHT))
        .items_center()
        .gap(px(8.))
        .children(custom_id)
        .child(div().flex_1())
        .children(task.priority.map(priority_mark))
}

/// How late `overdue` is, the parent of a Subtask, and the first person it is assigned to at
/// the far end.
fn due_row(overdue: &OverdueTask) -> impl IntoElement {
    let parent = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .children(parent_label(&overdue.task));
    let assignee = overdue.task.assignees.first().map(|user| {
        Avatar::for_user(user, px(AVATAR_SIDE))
            .ring(px(AVATAR_RING))
            .ring_color(rgb(colors().surface).into())
    });
    h_flex()
        .h(px(HIGHLIGHT_DUE_ROW_HEIGHT))
        .items_center()
        .gap(px(8.))
        .child(late_pill(overdue))
        .child(parent)
        .children(assignee)
}

/// The chip of an overdue Task: its Due date and how late it is.
fn late_pill(overdue: &OverdueTask) -> Pill {
    Pill::new(overdue.late_label.clone())
        .bg(rgb(colors().overdue))
        .text_color(rgb(colors().overdue_text))
        .font_weight(FontWeight::MEDIUM)
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use clickup::{Priority, User};
    use gpui_kit::TestAppContext;
    use jiff::civil::date;

    use super::*;
    use crate::features::home::buckets::HomeTasks;
    use crate::features::home::buckets::tests::{TODAY, at, due, page, task};
    use crate::features::home::card::HomeCard;

    /// Buckets with three overdue Tasks, the first with all the highlighted card shows.
    fn overdue_buckets() -> Rc<Buckets> {
        let mut first = due(task("a"), at(date(2026, 12, 1), 9, 0));
        first.custom_id = Some("NW-151".to_owned());
        first.priority = Some(Priority::Urgent);
        first.assignees.push(User {
            id: "183".to_owned(),
            username: "Sam Okafor".to_owned(),
            initials: Some("SO".to_owned()),
            color: Some("#7b68ee".to_owned()),
            avatar_url: None,
        });
        let mut subtask = due(task("b"), at(date(2026, 12, 8), 9, 0));
        subtask.parent_id = Some("a".to_owned());
        subtask.priority = Some(Priority::High);
        let tasks = vec![first, subtask, due(task("c"), at(date(2026, 12, 9), 9, 0))];
        Rc::new(HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY))
    }

    #[test]
    fn the_card_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) =
            cx.add_window_view(|_, _| HomeCard::<OverdueCard>::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for buckets in [Some(overdue_buckets()), Some(Rc::default()), None] {
            card.update(cx, |card, cx| card.set_buckets(buckets, cx));
            cx.run_until_parked();
        }
    }

    #[test]
    fn a_row_after_the_highlighted_task_shows_the_priority_of_its_task() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) =
            cx.add_window_view(|_, _| HomeCard::<OverdueCard>::new(WeakEntity::new_invalid()));

        card.update(cx, |card, cx| card.set_buckets(Some(overdue_buckets()), cx));
        cx.run_until_parked();

        assert!(cx.debug_bounds("home-priority-b").is_some());
    }

    #[test]
    fn the_card_grows_with_its_tasks() {
        let none = OverdueCard::body_height(Some(&Buckets::default()));
        let three = OverdueCard::body_height(Some(&overdue_buckets()));

        assert!(none < three, "{none} {three}");
    }

    #[test]
    fn the_card_keeps_its_place_while_home_loads() {
        assert_eq!(
            OverdueCard::body_height(None),
            OverdueCard::body_height(Some(&overdue_buckets()))
        );
    }
}
