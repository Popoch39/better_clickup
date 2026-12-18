//! The Overdue card of Home: how many Tasks assigned to the Authorized User are past their Due
//! date, then those Tasks, the one due longest ago first and drawn as the highlighted card. A
//! view of its own, cached by Home: a Task easing under the pointer draws this card again and
//! nothing else.

use clickup::AssignedTask;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, WeakEntity, Window, div, px, rgb,
};

use super::buckets::OverdueTask;
use super::card::{
    CARD_STAGGER, NOTE_LINE_HEIGHT, card_frame, card_height, card_note, card_title, row_delay,
    shimmer_block,
};
use super::load::HomeLoad;
use super::opening::open_task;
use super::task_row::{ROW_HEIGHT, parent_label, task_row};
use crate::components::{Avatar, Pill, PointerState};
use crate::features::board::priority_mark;
use crate::session::Session;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::{ease_control, rise_in_after};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, TEXT_SIZE, Typography as _};

/// The height of the heading, as high as its count.
const HEADING_HEIGHT: f32 = 32.;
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
/// How many Tasks stand in for those to come while Home loads.
const LOADING_TASKS: usize = 3;
/// The height of the note of a failed load: its reason, then what to do.
const FAILURE_HEIGHT: f32 = 2. * NOTE_LINE_HEIGHT;
/// Past this height, the Tasks scroll inside the card.
const MAX_BODY_HEIGHT: f32 = 480.;
/// The card is the first of the grid to rise in.
const PLACE: u32 = 1;

pub struct OverdueCard {
    load: HomeLoad,
    session: WeakEntity<Session>,
}

impl OverdueCard {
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

    /// Where the card lies in the grid with `load`: one column wide, as high as its Tasks up
    /// to a bound. A cached view is laid out from this style, not from its content.
    pub fn layout(load: &HomeLoad) -> StyleRefinement {
        StyleRefinement::default()
            .col_span(1)
            .h(px(card_height(HEADING_HEIGHT, body_height(load))))
    }

    fn heading(&self) -> AnyElement {
        let count = match &self.load {
            HomeLoad::Loaded(buckets) => Some(buckets.overdue.len()),
            HomeLoad::Loading | HomeLoad::Failed(_) => None,
        };
        let count = count.map(|count| {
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
        });
        h_flex()
            .h(px(HEADING_HEIGHT))
            .items_center()
            .gap(px(10.))
            .child(card_title("Overdue").flex_1())
            .children(count)
            .into_any_element()
    }

    fn body(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        match &self.load {
            HomeLoad::Loading => loading().into_any_element(),
            HomeLoad::Failed(message) => failed(message.clone()).into_any_element(),
            HomeLoad::Loaded(buckets) if buckets.overdue.is_empty() => {
                card_note("Nothing overdue").into_any_element()
            }
            HomeLoad::Loaded(buckets) => self.tasks(&buckets.overdue, window, cx),
        }
    }

    /// The overdue Tasks, the first highlighted, each rising in after the one before.
    fn tasks(&self, overdue: &[OverdueTask], window: &mut Window, cx: &mut App) -> AnyElement {
        let tasks = overdue.iter().enumerate().map(|(place, overdue)| {
            let id = &overdue.task.id;
            let task = if place == 0 {
                self.highlighted(overdue, window, cx).into_any_element()
            } else {
                task_row(
                    format!("overdue-row-{id}"),
                    &overdue.task,
                    late_pill(overdue),
                )
                .on_click(self.open_handler(&overdue.task))
                .into_any_element()
            };
            rise_in_after(
                div().flex_none().child(task),
                ElementId::from(format!("overdue-in-{id}")),
                row_delay(place),
            )
        });
        div()
            .id("overdue-tasks")
            .size_full()
            .overflow_y_scroll()
            .child(v_flex().gap(px(LIST_GAP)).children(tasks))
            .into_any_element()
    }

    /// The card of the Task due longest ago: its custom id and priority, its name, how late it
    /// is and who it is assigned to. Its edge eases in under the pointer, and its fill darkens
    /// under a press.
    fn highlighted(
        &self,
        overdue: &OverdueTask,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let task = &overdue.task;
        let id = ElementId::from(format!("overdue-highlight-{}", task.id));
        let pointer = PointerState::track(&id, window, cx);
        let resting: Hsla = rgb(colors().overdue_card).into();
        let edge_target = if pointer.hovered(cx) {
            rgb(colors().overdue_card_border).into()
        } else {
            resting
        };
        let fill_target = if pointer.pressed(cx) {
            rgb(colors().overdue).into()
        } else {
            resting
        };
        let edge = ease_control((id.clone(), "edge"), edge_target, window, cx);
        let fill = ease_control((id.clone(), "fill"), fill_target, window, cx);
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
            .on_click(self.open_handler(task))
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

    /// Opens `task`, as the Command palette does.
    fn open_handler(
        &self,
        task: &AssignedTask,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let (session, task) = (self.session.clone(), task.clone());
        move |_, _, cx| {
            // A Session already released has no Task to open.
            session
                .update(cx, |session, cx| open_task(&task, session, cx))
                .ok();
        }
    }
}

/// The height of the body of the card with `load`.
fn body_height(load: &HomeLoad) -> f32 {
    let height = match load {
        HomeLoad::Loading => tasks_height(LOADING_TASKS),
        HomeLoad::Loaded(buckets) => tasks_height(buckets.overdue.len()),
        HomeLoad::Failed(_) => FAILURE_HEIGHT,
    };
    height.min(MAX_BODY_HEIGHT)
}

/// The height of `count` Tasks, the first highlighted, or of the note that there is none.
fn tasks_height(count: usize) -> f32 {
    match count {
        0 => NOTE_LINE_HEIGHT,
        count => HIGHLIGHT_HEIGHT + (count - 1) as f32 * (ROW_HEIGHT + LIST_GAP),
    }
}

/// The Tasks to come, while Home loads.
fn loading() -> impl IntoElement {
    v_flex()
        .gap(px(LIST_GAP))
        .child(shimmer_block(HIGHLIGHT_HEIGHT))
        .children((1..LOADING_TASKS).map(|_| shimmer_block(ROW_HEIGHT)))
}

/// Why the Tasks could not load, and what brings them.
fn failed(message: SharedString) -> impl IntoElement {
    v_flex()
        .child(card_note(message).text_color(rgb(colors().danger)))
        .child(card_note("Home tries again as you come back to it."))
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

impl Render for OverdueCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = card_frame(self.heading(), self.body(window, cx)).text_size(px(TEXT_SIZE));
        rise_in_after(card, "overdue-card-in", CARD_STAGGER * PLACE)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use clickup::{Priority, User};
    use gpui_kit::TestAppContext;
    use jiff::civil::date;

    use super::*;
    use crate::features::home::buckets::tests::{TODAY, at, due, page, task};
    use crate::features::home::buckets::{Buckets, HomeTasks};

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
        let tasks = vec![first, subtask, due(task("c"), at(date(2026, 12, 9), 9, 0))];
        Rc::new(HomeTasks::from_pages([page(tasks, true)]).buckets(TODAY))
    }

    #[test]
    fn the_card_draws_in_every_state() {
        let mut cx = TestAppContext::single();
        cx.update(gpui_kit::init);
        let (card, cx) = cx.add_window_view(|_, _| OverdueCard::new(WeakEntity::new_invalid()));
        cx.run_until_parked();
        for load in [
            HomeLoad::Loaded(overdue_buckets()),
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
        let three = body_height(&HomeLoad::Loaded(overdue_buckets()));

        assert!(none < three, "{none} {three}");
    }

    #[test]
    fn the_card_keeps_its_place_while_home_loads() {
        assert_eq!(
            body_height(&HomeLoad::Loading),
            body_height(&HomeLoad::Loaded(overdue_buckets()))
        );
    }
}
