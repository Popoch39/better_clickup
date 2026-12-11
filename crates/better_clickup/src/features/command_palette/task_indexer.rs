//! The entity that keeps the Task index of the Workspace shown: it follows the Session, walks
//! the pages of the Tasks of that Workspace at the pace the index sets and within the background
//! budget of the Session, and asks for what changed since when the Command palette opens. An entity of its
//! own, apart from the Session: a page that lands notifies the Command palette, and nothing
//! else of the window.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use clickup::{Error, WorkspaceTasksPage};
use gpui_kit::{Context, Entity, Subscription, Task};

use super::task_index::{DeltaRequest, IndexState, IndexedTask, PageRequest, TaskIndex};
use crate::services::RuntimeBridge;
use crate::session::{BackgroundWork, Overview, Session, SessionState, Slot};

pub struct TaskIndexer {
    session: Entity<Session>,
    index: TaskIndex,
    /// The page in flight: the wait that keeps the pace of the walk, the wait for room in the
    /// background budget, then the request. Replacing or dropping it cancels them, and
    /// discards the answer.
    page_load: Option<Task<()>>,
    /// The page the walk holds back while the content of the Spaces loads, which it gives way
    /// to: it is asked for once that is over.
    yielded_page: Option<u32>,
    /// The page of the delta in flight. Replacing or dropping it cancels the request, and
    /// discards the answer.
    delta_load: Option<Task<()>>,
    _session_changed: Subscription,
}

impl TaskIndexer {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |indexer, _, cx| {
            indexer.follow_shown_workspace(cx);
            indexer.resume_yielded_page(cx);
        });
        let mut indexer = Self {
            session,
            index: TaskIndex::default(),
            page_load: None,
            yielded_page: None,
            delta_load: None,
            _session_changed: session_changed,
        };
        indexer.follow_shown_workspace(cx);
        indexer
    }

    /// The Tasks of the Workspace shown, as far as they are loaded.
    pub fn tasks(&self) -> &[Arc<IndexedTask>] {
        self.index.tasks()
    }

    /// Where the index stands.
    pub fn state(&self) -> IndexState {
        self.index.state()
    }

    /// Indexes the Workspace the Session shows. Another Workspace than the one indexed, or the
    /// end of the Session, cancels the walk in flight and drops what it loaded.
    fn follow_shown_workspace(&mut self, cx: &mut Context<Self>) {
        let shown = match self.session.read(cx).state() {
            SessionState::SignedIn {
                overview: Overview::Loaded(workspaces),
                selection,
                ..
            } => selection
                .shown_workspace(workspaces)
                .map(|shown| shown.workspace.id.as_str()),
            // While the overview loads, the Workspace shown is not known to have changed.
            SessionState::SignedIn { .. } => return,
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        };
        if !self.index.show_workspace(shown) {
            return;
        }
        self.delta_load = None;
        self.yielded_page = None;
        self.page_load = self.load_next_page(cx);
        cx.notify();
    }

    /// Asks ClickUp for the page the walk is at, once the wait that keeps its pace is over.
    /// None once the walk has ended.
    fn load_next_page(&mut self, cx: &mut Context<Self>) -> Option<Task<()>> {
        let PageRequest { page, delay } = self.index.next_request(SystemTime::now())?;
        Some(Self::send_page_after(page, delay, cx))
    }

    /// Sends the request of the page `page` once `wait` is over.
    fn send_page_after(page: u32, wait: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |indexer, cx| {
            cx.background_executor().timer(wait).await;
            indexer
                .update(cx, |indexer, cx| indexer.send_page(page, cx))
                .ok();
        })
    }

    /// Sends the request of the page `page` as soon as the background budget the walk shares
    /// with the loads of the content of the Spaces has room for it.
    fn send_page(&mut self, page: u32, cx: &mut Context<Self>) {
        let slot = self.session.update(cx, |session, _| {
            let budget = session.background_budget();
            let now = SystemTime::now();
            let slot = budget.slot(BackgroundWork::TaskPage, now);
            if slot == Slot::Now {
                budget.spend(BackgroundWork::TaskPage, now);
            }
            slot
        });
        self.page_load = match slot {
            Slot::Now => self.request_page(page, cx),
            Slot::Wait(wait) => Some(Self::send_page_after(page, wait, cx)),
            Slot::Yield => {
                self.yielded_page = Some(page);
                None
            }
        };
    }

    /// Sends the page the walk held back while the content of the Spaces loaded, if it did.
    fn resume_yielded_page(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.yielded_page.take() {
            self.send_page(page, cx);
        }
    }

    /// Asks ClickUp for the page `page` of the walk. None without a Session.
    fn request_page(&mut self, page: u32, cx: &mut Context<Self>) -> Option<Task<()>> {
        let client = self.session.read(cx).client()?;
        let workspace_id = self.index.workspace_id()?.to_owned();
        Some(RuntimeBridge::load(
            async move { client.workspace_tasks(&workspace_id, page).await },
            Self::finish_page,
            cx,
        ))
    }

    /// Carries on the walk from the page that failed. Nothing happens to a walk that did not
    /// fail.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        if self.index.state() != IndexState::Failed {
            return;
        }
        self.index.retry();
        self.page_load = self.load_next_page(cx);
        cx.notify();
    }

    fn finish_page(&mut self, result: Result<WorkspaceTasksPage, Error>, cx: &mut Context<Self>) {
        let changed = match result {
            Ok(page) => {
                self.index.apply_page(page);
                true
            }
            // A rate limit holds the walk and changes nothing that shows; any other failure
            // stops it, and what it loaded stays searchable.
            Err(error) => {
                let now = SystemTime::now();
                // A rate limit holds the loads of the content of the Spaces back too.
                if let Error::RateLimited { reset_at } = &error {
                    self.session.update(cx, |session, _| {
                        session.background_budget().rate_limited(*reset_at, now);
                    });
                }
                let before = self.index.state();
                self.index.page_failed(&error, now);
                self.index.state() != before
            }
        };
        self.page_load = self.load_next_page(cx);
        if changed {
            cx.notify();
        }
    }

    /// Asks ClickUp for the Tasks of the Workspace updated since the last pass, in place of a
    /// delta in flight, and brings the index up to date with them. Nothing is asked before the
    /// walk has started.
    pub fn catch_up(&mut self, cx: &mut Context<Self>) {
        let request = self.index.start_delta(SystemTime::now());
        self.delta_load = request.and_then(|request| self.load_delta_page(request, cx));
    }

    /// Drops the Task `task_id`, which turned out to be no longer in its List.
    pub fn drop_gone_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        if self.index.drop_gone_task(task_id) {
            cx.notify();
        }
    }

    /// Asks ClickUp for the page of the delta `request` tells. None without a Session.
    fn load_delta_page(
        &mut self,
        request: DeltaRequest,
        cx: &mut Context<Self>,
    ) -> Option<Task<()>> {
        let client = self.session.read(cx).client()?;
        let workspace_id = self.index.workspace_id()?.to_owned();
        let DeltaRequest { since, page } = request;
        Some(RuntimeBridge::load(
            async move {
                client
                    .workspace_tasks_updated_since(&workspace_id, since, page)
                    .await
            },
            Self::finish_delta_page,
            cx,
        ))
    }

    fn finish_delta_page(
        &mut self,
        result: Result<WorkspaceTasksPage, Error>,
        cx: &mut Context<Self>,
    ) {
        // A delta that fails says nothing: the index stays as it was, and the next one asks
        // again from the same last pass.
        let Ok(page) = result else {
            self.delta_load = None;
            return;
        };
        let revision = self.index.revision();
        let next = self.index.apply_delta(page);
        self.delta_load = next.and_then(|request| self.load_delta_page(request, cx));
        // A page that brings again what the index holds changes nothing the palette shows.
        if self.index.revision() != revision {
            cx.notify();
        }
    }
}
