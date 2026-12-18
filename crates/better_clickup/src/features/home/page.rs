//! Home: the header, with the date, a greeting to the Authorized User and the way into the
//! Command palette, over the grid of its cards. A view of its own, which the shell does not
//! cache: each card is a cached view of its own, so a card easing under the pointer draws that
//! card again and the light page around it, and reuses the other cards.
//!
//! Home walks the Tasks of the Workspace shown that are assigned to the Authorized User to the
//! last page once it becomes the page shown, and sorts them into its buckets off the UI thread.

use std::rc::Rc;

use clickup::{AssignedTasksPage, Client, Error};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, px, relative, rgb,
};
use jiff::ZonedDateTime;

use super::buckets::{Buckets, HomeTasks};
use super::greeting::{date_line, greeting};
use super::load::HomeLoad;
use super::no_due_date_card::NoDueDateCard;
use super::overdue_card::OverdueCard;
use super::search_button::SearchButton;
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
    overdue: Entity<OverdueCard>,
    no_due_date: Entity<NoDueDateCard>,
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
        let overdue = cx.new(|_| OverdueCard::new(session.downgrade()));
        let no_due_date = cx.new(|_| NoDueDateCard::new(session.downgrade()));
        let mut home = Self {
            session,
            search_button: cx.new(|_| SearchButton::new()),
            overdue,
            no_due_date,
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
            Ok::<_, Error>(HomeTasks::from_pages(pages).buckets(today()))
        };
        self.loading = Some(RuntimeBridge::load(work, Self::finish_load, cx));
    }

    fn finish_load(&mut self, result: Result<Buckets, Error>, cx: &mut Context<Self>) {
        self.loading = None;
        let load = match result {
            Ok(buckets) => HomeLoad::Loaded(Rc::new(buckets)),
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

    /// Hands `load` to every card.
    fn set_load(&mut self, load: HomeLoad, cx: &mut Context<Self>) {
        self.overdue
            .update(cx, |card, cx| card.set_load(load.clone(), cx));
        self.no_due_date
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
            .child(self.overdue.clone().cached(OverdueCard::layout(&self.load)))
            .child(
                self.no_due_date
                    .clone()
                    .cached(NoDueDateCard::layout(&self.load)),
            )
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
