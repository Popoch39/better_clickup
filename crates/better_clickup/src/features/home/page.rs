//! Home: the header, with the date, a greeting to the Authorized User and the way into the
//! Command palette, over the grid of its cards. A view of its own, which the shell does not
//! cache: each card is a cached view of its own, so a card easing under the pointer draws that
//! card again and the light page around it, and reuses the other cards.
//!
//! Home walks the Tasks of the Workspace shown that are assigned to the Authorized User to the
//! last page once it becomes the page shown, and sorts them into its buckets off the UI thread.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use clickup::{AssignedTasksPage, Client, Error};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, px, relative, rgb,
};
use jiff::ZonedDateTime;
use jiff::civil::Date;

use super::buckets::{Buckets, HomeTasks};
use super::greeting::{date_line, greeting};
use super::load::HomeLoad;
use super::midnight::until_next_midnight;
use super::overdue_card::OverdueCard;
use super::search_button::SearchButton;
use super::today_card::TodayCard;
use super::upcoming_card::UpcomingCard;
use crate::features::board::today;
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

pub struct HomePage {
    session: Entity<Session>,
    search_button: Entity<SearchButton>,
    today: Entity<TodayCard>,
    overdue: Entity<OverdueCard>,
    upcoming: Entity<UpcomingCard>,
    /// The Tasks loaded, which a new day sorts again without a request.
    tasks: Option<Arc<HomeTasks>>,
    /// The local day the buckets shown are those of.
    sorted_on: Option<Date>,
    /// The wait for the next local midnight, then the sort of the Tasks for the new day.
    /// Dropping it cancels both.
    midnight: Option<Task<()>>,
    /// The Workspace whose Tasks Home shows; none without a Session.
    workspace_id: Option<String>,
    load: HomeLoad,
    header: HeaderText,
    /// Whether Home is the page the main area shows.
    shown: bool,
    /// The load in flight. Dropping it cancels it.
    loading: Option<Task<()>>,
    _session_changed: Subscription,
}

/// What the header says, worked out as Home shows rather than on every render.
#[derive(Default)]
struct HeaderText {
    date: SharedString,
    greeting: SharedString,
}

impl HomePage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |home, _, cx| home.follow_session(cx));
        let today = cx.new(|_| TodayCard::new(session.downgrade()));
        let overdue = cx.new(|_| OverdueCard::new(session.downgrade()));
        let upcoming = cx.new(|_| UpcomingCard::new(session.downgrade()));
        let mut home = Self {
            session,
            search_button: cx.new(|_| SearchButton::new()),
            today,
            overdue,
            upcoming,
            tasks: None,
            sorted_on: None,
            midnight: None,
            workspace_id: None,
            load: HomeLoad::Loading,
            header: HeaderText::default(),
            shown: false,
            loading: None,
            _session_changed: session_changed,
        };
        home.follow_session(cx);
        home
    }

    /// Tells Home whether it is the page shown. Becoming it loads the Tasks of the Workspace
    /// shown unless they are loaded, and greets for the time of day.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown == shown {
            return;
        }
        self.shown = shown;
        if shown {
            self.write_header(cx);
            self.load_if_needed(cx);
            cx.notify();
        }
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
        self.load_if_needed(cx);
    }

    /// Walks the Tasks of the Workspace shown that are assigned to the Authorized User, while
    /// Home is shown and they are neither loaded nor loading.
    fn load_if_needed(&mut self, cx: &mut Context<Self>) {
        if !self.shown || self.loading.is_some() || matches!(self.load, HomeLoad::Loaded(_)) {
            return;
        }
        let session = self.session.read(cx);
        let (Some(workspace_id), Some(client), SessionState::SignedIn { user, .. }) =
            (self.workspace_id.clone(), session.client(), session.state())
        else {
            return;
        };
        let assignee_id = user.id.clone();
        if matches!(self.load, HomeLoad::Failed(_)) {
            self.set_load(HomeLoad::Loading, cx);
        }
        let work = async move {
            let pages = assigned_task_pages(&client, &workspace_id, &assignee_id).await?;
            Ok::<_, Error>(Sorted::new(HomeTasks::from_pages(pages), today()))
        };
        self.loading = Some(RuntimeBridge::load(work, Self::finish_load, cx));
    }

    fn finish_load(&mut self, result: Result<Sorted, Error>, cx: &mut Context<Self>) {
        self.loading = None;
        let load = match result {
            Ok(sorted) => {
                self.tasks = Some(sorted.tasks);
                self.sorted_on = Some(sorted.day);
                self.wait_for_midnight(cx);
                HomeLoad::Loaded(Rc::new(sorted.buckets))
            }
            Err(error) => {
                if ends_session(&error) {
                    self.session
                        .update(cx, |session, cx| session.end_refused(cx));
                }
                HomeLoad::Failed(failure_message(&error))
            }
        };
        self.set_load(load, cx);
    }

    /// Waits for the next local midnight, then sorts the Tasks loaded for the new day: one
    /// timer, which the sort arms again. A day already past, as when a load ends after
    /// midnight, sorts them at once.
    fn wait_for_midnight(&mut self, cx: &mut Context<Self>) {
        let now = ZonedDateTime::now();
        let wait = if self.sorted_on == Some(now.date()) {
            until_next_midnight(&now)
        } else {
            Duration::ZERO
        };
        self.midnight = Some(cx.spawn(async move |home, cx| {
            cx.background_executor().timer(wait).await;
            home.update(cx, |home, cx| home.sort_for_today(cx)).ok();
        }));
    }

    /// Sorts the Tasks loaded into the buckets of today, off the UI thread and without a
    /// request. A timer that woke before midnight waits again.
    fn sort_for_today(&mut self, cx: &mut Context<Self>) {
        let Some(tasks) = self.tasks.clone() else {
            self.midnight = None;
            return;
        };
        let day = today();
        if self.sorted_on == Some(day) {
            self.wait_for_midnight(cx);
            return;
        }
        let sorting = cx.background_spawn(async move { tasks.buckets(day) });
        self.midnight = Some(cx.spawn(async move |home, cx| {
            let buckets = sorting.await;
            home.update(cx, |home, cx| home.finish_sort(day, buckets, cx))
                .ok();
        }));
    }

    /// Shows the buckets of the new `day`, dates the header that day, and waits for the next.
    fn finish_sort(&mut self, day: Date, buckets: Buckets, cx: &mut Context<Self>) {
        self.sorted_on = Some(day);
        self.write_header(cx);
        self.set_load(HomeLoad::Loaded(Rc::new(buckets)), cx);
        self.wait_for_midnight(cx);
    }

    /// Drops the Tasks loaded, and the wait for midnight that would sort them again.
    fn forget_tasks(&mut self) {
        self.tasks = None;
        self.sorted_on = None;
        self.midnight = None;
    }

    /// Hands `load` to every card.
    fn set_load(&mut self, load: HomeLoad, cx: &mut Context<Self>) {
        self.today
            .update(cx, |card, cx| card.set_load(load.clone(), cx));
        self.overdue
            .update(cx, |card, cx| card.set_load(load.clone(), cx));
        self.upcoming
            .update(cx, |card, cx| card.set_load(load.clone(), cx));
        self.load = load;
        cx.notify();
    }

    /// Dates the header today and greets the Authorized User for the time of day.
    fn write_header(&mut self, cx: &Context<Self>) {
        let now = ZonedDateTime::now();
        let username = match self.session.read(cx).state() {
            SessionState::SignedIn { user, .. } => user.username.as_str(),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => "",
        };
        self.header = HeaderText {
            date: date_line(now.date()).into(),
            greeting: greeting(username, now.hour()).into(),
        };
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
            .child(self.search_button.clone().cached(SearchButton::layout()))
    }

    /// The cards, laid out in `columns` columns. Each is cached: its frames draw it alone.
    fn grid(&self, columns: u16) -> impl IntoElement {
        div()
            .grid()
            .grid_cols(columns)
            .gap(px(SHELL_GAP))
            .child(
                self.today
                    .clone()
                    .cached(TodayCard::layout(&self.load, columns)),
            )
            .child(self.overdue.clone().cached(OverdueCard::layout(&self.load)))
            .child(
                self.upcoming
                    .clone()
                    .cached(UpcomingCard::layout(&self.load, columns)),
            )
    }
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
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let columns =
            main_area_columns(window.viewport_size().width, MIN_COLUMN_WIDTH, MAX_COLUMNS);
        div().id("home-page").size_full().overflow_y_scroll().child(
            v_flex()
                .gap(px(16.))
                .child(self.header())
                .child(self.grid(columns)),
        )
    }
}
