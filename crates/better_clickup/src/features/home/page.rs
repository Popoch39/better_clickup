//! Home: the header, with the date, a greeting to the Authorized User and the way into the
//! Command palette, over the grid of its cards. A view of its own, which the shell does not
//! cache: each card is a cached view of its own, so a card easing under the pointer draws that
//! card again and the light page around it, and reuses the other cards. The rows of the grid fit
//! the main area, so that the cards keep still and the page does not scroll them.
//!
//! Home walks the Tasks of the Workspace shown that are assigned to the Authorized User to the
//! last page once it becomes the page shown, and sorts them into its buckets off the UI thread.
//! Its Refresh loads them again in full while it is shown (ADR 0010); a load that brings the
//! same buckets draws nothing again.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::{AssignedTasksPage, Client, Error};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window, div, px, relative, rgb,
};
use jiff::ZonedDateTime;
use jiff::civil::Date;

use super::buckets::{Buckets, HomeTasks};
use super::card::{CardContent, HomeCard};
use super::card_rows::{least_row_height, row_sizes};
use super::greeting::{date_line, greeting, until_the_header_changes};
use super::load::HomeLoad;
use super::no_due_date_card::NoDueDateCard;
use super::overdue_card::OverdueCard;
use super::refresh::{Failure, HomeRefresh, Lane};
use super::search_button::SearchButton;
use super::today_card::TodayCard;
use super::upcoming_card::UpcomingCard;
use super::updated_label::{ReloadAsked, UpdatedLabel};
use crate::components::{Button, ButtonKind, EmptyState};
use crate::features::board::{Now, today};
use crate::format::failure_message;
use crate::services::RuntimeBridge;
use crate::session::{Overview, Session, SessionState, ends_session};
use crate::theme::metrics::{SHELL_GAP, main_area_columns};
use crate::theme::motion::rise_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The narrowest a column of cards gets before the grid drops one, and the most columns, as
/// the design lays them out.
const MIN_COLUMN_WIDTH: f32 = 260.;
const MAX_COLUMNS: u16 = 3;
const GREETING_SIZE: f32 = 32.;
/// How often "Updated … ago" is told the time while Home is shown, so that it ages.
const CLOCK_TICK: Duration = Duration::from_secs(15);
/// The height of what Home shows in place of its cards when its first load failed.
const FAILURE_HEIGHT: f32 = 360.;

pub struct HomePage {
    session: Entity<Session>,
    search_button: Entity<SearchButton>,
    today: Entity<HomeCard<TodayCard>>,
    overdue: Entity<HomeCard<OverdueCard>>,
    upcoming: Entity<HomeCard<UpcomingCard>>,
    /// The Tasks loaded, which a new day sorts again without a request.
    tasks: Option<Arc<HomeTasks>>,
    /// The local day the buckets shown are those of.
    sorted_on: Option<Date>,
    /// The wait for the header to read otherwise, as the greeting or the day changes, while
    /// Home is shown. Dropping it cancels it.
    clock_turn: Option<Task<()>>,
    /// The sort of the Tasks loaded for a new day. Dropping it cancels it.
    sorting: Option<Task<()>>,
    updated_label: Entity<UpdatedLabel>,
    no_due_date: Entity<HomeCard<NoDueDateCard>>,
    /// The Workspace whose Tasks Home shows; none without a Session.
    workspace_id: Option<String>,
    load: HomeLoad,
    header: HeaderText,
    /// Whether Home is the page the main area shows.
    shown: bool,
    /// The load in flight. Dropping it cancels it.
    loading: Option<Task<()>>,
    /// When to load again, and what a failed load leaves on screen.
    refresh: HomeRefresh,
    /// The wake of the next load due. Dropping it cancels it.
    refresh_timer: Option<Task<()>>,
    /// Ages "Updated … ago" while Home is shown.
    clock: Option<Task<()>>,
    _session_changed: Subscription,
    _window_activation: Subscription,
    _reload_asked: Subscription,
}

/// What the header says, worked out as Home shows rather than on every render.
#[derive(Default, PartialEq)]
struct HeaderText {
    date: SharedString,
    greeting: SharedString,
}

impl HomePage {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |home, _, cx| home.follow_session(cx));
        let window_activation = cx.observe_window_activation(window, |home, window, cx| {
            home.set_focused(window.is_window_active(), cx);
        });
        let today = cx.new(|_| HomeCard::new(session.downgrade()));
        let overdue = cx.new(|_| HomeCard::new(session.downgrade()));
        let upcoming = cx.new(|_| HomeCard::new(session.downgrade()));
        let updated_label = cx.new(|_| UpdatedLabel::default());
        let reload_asked = cx.subscribe(&updated_label, |home, _, _: &ReloadAsked, cx| {
            home.reload(cx)
        });
        let no_due_date = cx.new(|_| HomeCard::new(session.downgrade()));
        let mut home = Self {
            session,
            search_button: cx.new(|_| SearchButton::new()),
            today,
            overdue,
            upcoming,
            tasks: None,
            sorted_on: None,
            clock_turn: None,
            sorting: None,
            updated_label,
            no_due_date,
            workspace_id: None,
            load: HomeLoad::Loading,
            header: HeaderText::default(),
            shown: false,
            loading: None,
            refresh: HomeRefresh::new(window.is_window_active()),
            refresh_timer: None,
            clock: None,
            _session_changed: session_changed,
            _window_activation: window_activation,
            _reload_asked: reload_asked,
        };
        home.follow_session(cx);
        home
    }

    /// Tells Home whether it is the page shown. Becoming it loads the Tasks of the Workspace
    /// shown again, greets for the time of day and sorts the Tasks for a day that turned while
    /// it was not; no load runs while it is not, and the header follows the clock only while it
    /// is.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown == shown {
            return;
        }
        self.shown = shown;
        let lane = self.refresh.show(shown, Instant::now());
        self.start_load(lane, cx);
        self.schedule_refresh(cx);
        self.clock = shown.then(|| Self::tick_clock(cx));
        self.clock_turn = shown.then(|| Self::wait_for_clock_turn(cx));
        if shown {
            self.write_header(cx);
            self.sort_for_today(cx);
            self.show_freshness(cx);
            cx.notify();
        }
    }

    /// Takes in whether the window has the focus: Home loads again as it regains it, and no load
    /// runs without it.
    fn set_focused(&mut self, focused: bool, cx: &mut Context<Self>) {
        let lane = self.refresh.focus(focused, Instant::now());
        self.start_load(lane, cx);
        self.schedule_refresh(cx);
    }

    /// Loads again as the user asks: Retry, or a click on "Updated … ago". A failed first load
    /// shows the shimmer again meanwhile.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let lane = self.refresh.reload(Instant::now());
        if matches!(self.load, HomeLoad::Failed(_)) {
            self.set_load(HomeLoad::Loading, cx);
        }
        self.start_load(lane, cx);
        self.schedule_refresh(cx);
    }

    /// Shows the Workspace the Session shows. Another Workspace, or the end of the Session,
    /// cancels the load in flight and drops the Tasks loaded.
    fn follow_session(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        // While the overview loads, the Workspace shown is not known to have changed.
        if matches!(
            session.state(),
            SessionState::SignedIn {
                overview: Overview::Loading | Overview::Failed(_),
                ..
            }
        ) {
            return;
        }
        let shown = session
            .shown_workspace()
            .map(|shown| shown.workspace.id.clone());
        if shown == self.workspace_id {
            return;
        }
        self.workspace_id = shown;
        self.loading = None;
        self.forget_tasks();
        self.set_load(HomeLoad::Loading, cx);
        self.write_header(cx);
        let lane = self.refresh.restart(Instant::now());
        self.start_load(lane, cx);
        self.schedule_refresh(cx);
        self.show_freshness(cx);
    }

    /// Walks the Tasks of the Workspace shown that are assigned to the Authorized User, through
    /// `lane` of the pacing of the client, when the Refresh asks for a load.
    fn start_load(&mut self, lane: Option<Lane>, cx: &mut Context<Self>) {
        let Some(lane) = lane else {
            return;
        };
        let session = self.session.read(cx);
        let (Some(workspace_id), Some(client), SessionState::SignedIn { user, .. }) =
            (self.workspace_id.clone(), session.client(), session.state())
        else {
            return;
        };
        let client = match lane {
            Lane::Foreground => client,
            Lane::Background => Arc::new(client.background()),
        };
        let assignee_id = user.id.clone();
        let work = async move {
            let pages = assigned_task_pages(&client, &workspace_id, &assignee_id).await?;
            Ok::<_, Error>(Sorted::new(HomeTasks::from_pages(pages), today()))
        };
        self.loading = Some(RuntimeBridge::load(work, Self::finish_load, cx));
    }

    fn finish_load(&mut self, result: Result<Sorted, Error>, cx: &mut Context<Self>) {
        self.loading = None;
        match result {
            Ok(sorted) => {
                self.refresh.loaded(Instant::now());
                self.tasks = Some(sorted.tasks);
                self.sorted_on = Some(sorted.day);
                self.show_buckets(sorted.buckets, cx);
                // The day may have turned during the load.
                self.sort_for_today(cx);
            }
            Err(error) => self.fail_load(&error, cx),
        }
        self.schedule_refresh(cx);
        self.show_freshness(cx);
    }

    /// Hands `buckets` to the cards, unless they are those shown: a load that changes nothing
    /// draws nothing again.
    fn show_buckets(&mut self, buckets: Buckets, cx: &mut Context<Self>) {
        if matches!(&self.load, HomeLoad::Loaded(shown) if **shown == buckets) {
            return;
        }
        self.set_load(HomeLoad::Loaded(Rc::new(buckets)), cx);
    }

    /// Takes in a failed load: the Tasks shown stay, and a failed first load says why.
    fn fail_load(&mut self, error: &Error, cx: &mut Context<Self>) {
        if ends_session(error) {
            self.session
                .update(cx, |session, cx| session.end_refused(cx));
        }
        if self.refresh.failed(error, Now::current()) == Failure::KeepShown {
            return;
        }
        let message = failure_message(error);
        if !matches!(&self.load, HomeLoad::Failed(shown) if *shown == message) {
            self.set_load(HomeLoad::Failed(message), cx);
        }
    }

    /// Wakes Home when its next load is due, in place of the wake planned so far. None is
    /// planned while Home is not shown, the window has no focus or a load is in flight.
    fn schedule_refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_timer = self.refresh.next_due().map(|due| {
            cx.spawn(async move |home, cx| {
                let wait = due.saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                home.update(cx, |home, cx| home.run_due_load(cx)).ok();
            })
        });
    }

    fn run_due_load(&mut self, cx: &mut Context<Self>) {
        let lane = self.refresh.tick(Instant::now());
        self.start_load(lane, cx);
        self.schedule_refresh(cx);
    }

    /// Tells "Updated … ago" the time now and then, for as long as the task lives.
    fn tick_clock(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |home, cx| {
            loop {
                cx.background_executor().timer(CLOCK_TICK).await;
                let ticked = home.update(cx, |home, cx| home.show_freshness(cx));
                if ticked.is_err() {
                    break;
                }
            }
        })
    }

    /// Tells "Updated … ago" how fresh Home is now; it draws again only if it reads otherwise.
    fn show_freshness(&self, cx: &mut Context<Self>) {
        let freshness = self.refresh.freshness(Instant::now());
        self.updated_label
            .update(cx, |label, cx| label.set_freshness(freshness, cx));
    }

    /// Waits for the header to read otherwise, as the greeting or the day changes: one timer to
    /// the next turn of the clock, which the turn arms again.
    fn wait_for_clock_turn(cx: &mut Context<Self>) -> Task<()> {
        let wait = until_the_header_changes(&ZonedDateTime::now());
        cx.spawn(async move |home, cx| {
            cx.background_executor().timer(wait).await;
            home.update(cx, |home, cx| home.turn_clock(cx)).ok();
        })
    }

    /// Greets for the new time of day, or dates the header and sorts the Tasks loaded for the
    /// new day, then waits for the next turn. A timer that woke early changes nothing and waits
    /// again.
    fn turn_clock(&mut self, cx: &mut Context<Self>) {
        if self.write_header(cx) {
            cx.notify();
        }
        self.sort_for_today(cx);
        self.clock_turn = Some(Self::wait_for_clock_turn(cx));
    }

    /// Sorts the Tasks loaded into the buckets of today, off the UI thread and without a
    /// request, unless they are sorted for today already.
    fn sort_for_today(&mut self, cx: &mut Context<Self>) {
        let day = today();
        let Some(tasks) = self.tasks.clone() else {
            return;
        };
        if self.sorted_on == Some(day) {
            return;
        }
        let sorting = cx.background_spawn(async move { tasks.buckets(day) });
        self.sorting = Some(cx.spawn(async move |home, cx| {
            let buckets = sorting.await;
            home.update(cx, |home, cx| home.finish_sort(day, buckets, cx))
                .ok();
        }));
    }

    /// Shows the buckets of the new `day`.
    fn finish_sort(&mut self, day: Date, buckets: Buckets, cx: &mut Context<Self>) {
        self.sorting = None;
        self.sorted_on = Some(day);
        self.show_buckets(buckets, cx);
    }

    /// Drops the Tasks loaded, and the sort of them for a new day.
    fn forget_tasks(&mut self) {
        self.tasks = None;
        self.sorted_on = None;
        self.sorting = None;
    }

    /// Takes in `load`, and hands every card the buckets it brought: none while Home loads.
    /// A failed load draws no card.
    fn set_load(&mut self, load: HomeLoad, cx: &mut Context<Self>) {
        let buckets = load.buckets().cloned();
        self.today
            .update(cx, |card, cx| card.set_buckets(buckets.clone(), cx));
        self.overdue
            .update(cx, |card, cx| card.set_buckets(buckets.clone(), cx));
        self.upcoming
            .update(cx, |card, cx| card.set_buckets(buckets.clone(), cx));
        self.no_due_date
            .update(cx, |card, cx| card.set_buckets(buckets, cx));
        self.load = load;
        cx.notify();
    }

    /// Dates the header today and greets the Authorized User for the time of day; tells
    /// whether it reads otherwise than before.
    fn write_header(&mut self, cx: &Context<Self>) -> bool {
        let now = ZonedDateTime::now();
        let username = match self.session.read(cx).state() {
            SessionState::SignedIn { user, .. } => user.username.as_str(),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => "",
        };
        let header = HeaderText {
            date: date_line(now.date()).into(),
            greeting: greeting(username, now.hour()).into(),
        };
        let changed = header != self.header;
        self.header = header;
        changed
    }

    /// The date and the greeting, beside the button that opens the Command palette.
    fn header(&self) -> impl IntoElement {
        let date = div()
            .text_size(px(SMALL_TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(colors().muted))
            .child(self.header.date.clone());
        let greeting = div()
            .mt(px(4.))
            .title_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(GREETING_SIZE))
            .line_height(relative(1.1))
            .text_color(rgb(colors().ink))
            .child(self.header.greeting.clone());
        let title = v_flex()
            .flex_1()
            .min_w(px(240.))
            .child(date)
            .child(greeting);
        h_flex()
            .flex_wrap()
            .items_end()
            .gap(px(12.))
            .pt(px(4.))
            .px(px(4.))
            .child(rise_in(title, "home-title-in"))
            .child(self.updated_label.clone().cached(UpdatedLabel::layout()))
            .child(self.search_button.clone().cached(SearchButton::layout()))
    }

    /// What replaces the cards when the first load failed: why, and Retry.
    fn failure(&self, message: SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let retry = Button::new("home-retry", ButtonKind::Ghost, "Retry")
            .on_click(cx.listener(|home, _, _, cx| home.reload(cx)));
        let failure =
            EmptyState::new(IconName::TriangleAlert, "Could not load Home", message).action(retry);
        rise_in(
            div().h(px(FAILURE_HEIGHT)).child(failure),
            "home-failure-in",
        )
    }

    /// The cards in rows of a grid of `columns` columns, the rows sized to the main area. Each
    /// card is cached: its frames draw it alone.
    fn grid(&self, columns: u16) -> Vec<AnyElement> {
        let buckets = self.load.buckets().map(Rc::as_ref);
        let slots = [
            CardSlot::of(&self.today, buckets, columns),
            CardSlot::of(&self.overdue, buckets, columns),
            CardSlot::of(&self.upcoming, buckets, columns),
            CardSlot::of(&self.no_due_date, buckets, columns),
        ];
        let spans = slots.each_ref().map(|slot| slot.span);
        let mut slots = slots.into_iter();
        row_sizes(&spans, columns)
            .into_iter()
            .map(|size| card_row(columns, slots.by_ref().take(size)).into_any_element())
            .collect()
    }
}

/// A card of Home, cached, with how many columns it spans and how high it asks to be.
struct CardSlot {
    card: AnyElement,
    span: u16,
    height: f32,
}

impl CardSlot {
    fn of<C: CardContent>(
        card: &Entity<HomeCard<C>>,
        buckets: Option<&Buckets>,
        columns: u16,
    ) -> Self {
        Self {
            card: card
                .clone()
                .cached(HomeCard::<C>::layout(columns))
                .into_any_element(),
            span: HomeCard::<C>::span(columns),
            height: HomeCard::<C>::height(buckets),
        }
    }
}

/// The place of the cards under the header, filling the rest of the main area with `rows`. The
/// rows fit it: the cards scroll their own Tasks, and the place scrolls only once every row is
/// down to its least height.
fn card_area(rows: Vec<AnyElement>) -> impl IntoElement {
    div()
        .id("home-cards")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(SHELL_GAP))
        .children(rows)
}

/// A row of `slots` in a grid of `columns`: as high as its highest card where the main area has
/// room, shrinking with the other rows where it has not. Its cards stretch to its height.
fn card_row(columns: u16, slots: impl Iterator<Item = CardSlot>) -> Div {
    let (cards, heights): (Vec<AnyElement>, Vec<f32>) =
        slots.map(|slot| (slot.card, slot.height)).unzip();
    let height = heights.into_iter().fold(0., f32::max);
    div()
        .grid()
        .grid_cols(columns)
        .grid_rows(1)
        .gap(px(SHELL_GAP))
        .h(px(height))
        .min_h(px(least_row_height(height)))
        .children(cards)
}

/// The Tasks of a load, sorted into the buckets of the local `day` they were sorted on.
struct Sorted {
    tasks: Arc<HomeTasks>,
    day: Date,
    buckets: Buckets,
}

impl Sorted {
    fn new(tasks: HomeTasks, day: Date) -> Self {
        Self {
            buckets: tasks.buckets(day),
            tasks: Arc::new(tasks),
            day,
        }
    }
}

/// Every page of the Tasks of the Workspace `workspace_id` assigned to the user `assignee_id`,
/// walked to the last one.
async fn assigned_task_pages(
    client: &Client,
    workspace_id: &str,
    assignee_id: &str,
) -> Result<Vec<AssignedTasksPage>, Error> {
    let mut pages = Vec::new();
    for page in 0.. {
        let loaded = client
            .assigned_tasks(workspace_id, assignee_id, page)
            .await?;
        let is_last = loaded.is_last;
        pages.push(loaded);
        if is_last {
            break;
        }
    }
    Ok(pages)
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns =
            main_area_columns(window.viewport_size().width, MIN_COLUMN_WIDTH, MAX_COLUMNS);
        let body: Vec<AnyElement> = match &self.load {
            HomeLoad::Failed(message) => vec![self.failure(message.clone(), cx).into_any_element()],
            HomeLoad::Loading | HomeLoad::Loaded(_) => self.grid(columns),
        };
        v_flex()
            .size_full()
            .gap(px(16.))
            .child(div().flex_none().child(self.header()))
            .child(card_area(body))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Pixels, TestAppContext};

    use super::*;

    /// The height of the test window, and of the header above the cards in it.
    const WINDOW_HEIGHT: f32 = 1095.;
    const HEADER_HEIGHT: f32 = 100.;

    /// Rows of one card each, asking to be as high as `heights`, under a header.
    struct Rows {
        heights: Vec<f32>,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let rows = self
                .heights
                .iter()
                .enumerate()
                .map(|(place, &height)| {
                    let card = div()
                        .debug_selector(move || format!("card-{place}"))
                        .into_any_element();
                    let slot = CardSlot {
                        card,
                        span: 1,
                        height,
                    };
                    card_row(1, std::iter::once(slot)).into_any_element()
                })
                .collect();
            v_flex()
                .size_full()
                .child(div().flex_none().h(px(HEADER_HEIGHT)))
                .child(card_area(rows))
        }
    }

    /// Where the cards of rows asking to be as high as `heights` lie, at most six.
    fn card_bounds(heights: &[f32]) -> Vec<Bounds<Pixels>> {
        const CARDS: [&str; 6] = ["card-0", "card-1", "card-2", "card-3", "card-4", "card-5"];
        let mut cx = TestAppContext::single();
        let (_, cx) = cx.add_window_view(|_, _| Rows {
            heights: heights.to_vec(),
        });
        cx.run_until_parked();
        CARDS[..heights.len()]
            .iter()
            .map(|card| cx.debug_bounds(card).expect(card))
            .collect()
    }

    #[test]
    fn rows_too_high_for_the_main_area_shrink_to_fit_it() {
        let [first, second] = card_bounds(&[700., 700.])[..] else {
            unreachable!("two rows");
        };

        assert!(first.size.height < px(700.), "{first:?}");
        assert!(second.bottom() <= px(WINDOW_HEIGHT), "{second:?}");
    }

    #[test]
    fn rows_the_main_area_has_room_for_are_as_high_as_their_cards_ask() {
        let [first, second] = card_bounds(&[300., 200.])[..] else {
            unreachable!("two rows");
        };

        assert_eq!(
            [first.size.height, second.size.height],
            [px(300.), px(200.)]
        );
    }

    #[test]
    fn rows_shrink_no_lower_than_their_least_height_and_scroll_past_the_main_area() {
        let cards = card_bounds(&[2000.; 6]);

        let least = px(least_row_height(2000.));
        assert!(
            cards.iter().all(|card| card.size.height == least),
            "{cards:?}"
        );
        assert!(cards[5].bottom() > px(WINDOW_HEIGHT), "{cards:?}");
    }
}
