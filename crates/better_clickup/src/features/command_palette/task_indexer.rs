//! The entity that keeps the Task index of the Workspace shown: it follows the Session, and
//! walks the pages of the Tasks of that Workspace at the pace the index sets. An entity of its
//! own, apart from the Session: a page that lands notifies the Command palette, and nothing
//! else of the window.

use std::time::SystemTime;

use clickup::{Error, WorkspaceTasksPage};
use gpui_kit::{Context, Entity, Subscription, Task};

use super::task_index::{IndexState, PageRequest, TaskIndex};
use crate::services::RuntimeBridge;
use crate::session::{Overview, Session, SessionState};

pub struct TaskIndexer {
    session: Entity<Session>,
    index: TaskIndex,
    /// The page in flight: the wait that keeps the pace of the walk, then the request.
    /// Replacing or dropping it cancels both, and discards the answer.
    page_load: Option<Task<()>>,
    _session_changed: Subscription,
}

impl TaskIndexer {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |indexer, _, cx| {
            indexer.follow_shown_workspace(cx);
        });
        let mut indexer = Self {
            session,
            index: TaskIndex::default(),
            page_load: None,
            _session_changed: session_changed,
        };
        indexer.follow_shown_workspace(cx);
        indexer
    }

    pub fn index(&self) -> &TaskIndex {
        &self.index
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
        self.page_load = self.load_next_page(cx);
        cx.notify();
    }

    /// Asks ClickUp for the page the walk is at, once the wait that keeps its pace is over.
    /// None once the walk has ended, or without a Session.
    fn load_next_page(&mut self, cx: &mut Context<Self>) -> Option<Task<()>> {
        let client = self.session.read(cx).client()?;
        let workspace_id = self.index.workspace_id()?.to_owned();
        let PageRequest { page, delay } = self.index.next_request(SystemTime::now())?;
        Some(RuntimeBridge::load(
            async move {
                tokio::time::sleep(delay).await;
                client.workspace_tasks(&workspace_id, page).await
            },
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
                let before = self.index.state();
                self.index.page_failed(&error, SystemTime::now());
                self.index.state() != before
            }
        };
        self.page_load = self.load_next_page(cx);
        if changed {
            cx.notify();
        }
    }
}
