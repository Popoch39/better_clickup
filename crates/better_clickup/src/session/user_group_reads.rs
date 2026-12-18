//! The reads of the User groups of every Workspace of the Session, the one shown first, which the
//! Session runs in the background, once per Workspace, within the share of the rate limit the
//! background work is left. [`UserGroups`] decides which read to send and keeps their answers,
//! which the watch for Notifications is told of.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use clickup::{Client, Error, UserGroup};
use gpui_kit::{Context, Task};

use super::background_budget::{BackgroundWork, Slot};
use super::entity::Session;
use super::state::{Overview, SessionState};
use super::user_groups::UserGroups;
use crate::services::RuntimeBridge;

/// The User groups of the Authorized User, with the reads that bring them.
#[derive(Default)]
pub(super) struct UserGroupReads {
    groups: UserGroups,
    /// The reads in flight, by Workspace. Dropping one cancels it and discards its result.
    in_flight: HashMap<String, Task<()>>,
    /// The wait for room in the rate limit, while it leaves the read none.
    wait: Option<Task<()>>,
}

impl Session {
    /// The User groups the Authorized User belongs to in the Workspace shown, as far as they
    /// are read: none until then.
    pub fn user_groups(&self) -> Rc<[UserGroup]> {
        self.shown_workspace().map_or_else(
            || Rc::from([]),
            |shown| self.user_group_reads.groups.of(&shown.workspace.id),
        )
    }

    /// Every User group of the Workspace shown, which the composer offers to Mention, as far as
    /// they are read: none until then.
    pub fn workspace_user_groups(&self) -> Rc<[UserGroup]> {
        self.shown_workspace().map_or_else(
            || Rc::from([]),
            |shown| self.user_group_reads.groups.all_of(&shown.workspace.id),
        )
    }

    /// The User groups the Authorized User belongs to in `workspace_id`, once their read is
    /// answered: none when it failed, `None` until then.
    pub(super) fn known_user_groups(&self, workspace_id: &str) -> Option<Rc<[UserGroup]>> {
        self.user_group_reads.groups.known_of(workspace_id)
    }

    /// Reads the User groups of each Workspace of the Session, the one shown first, unless they
    /// were read or asked for in the Session already; as far as the rate limit leaves room,
    /// the others once it does.
    pub(super) fn read_user_groups(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client() else {
            return;
        };
        for workspace_id in self.workspaces_without_user_groups() {
            let now = SystemTime::now();
            if let Slot::Wait(wait) = self.background.slot(BackgroundWork::UserGroups, now) {
                self.user_group_reads.wait = Some(Self::wait_for_user_groups(wait, cx));
                return;
            }
            self.background.spend(BackgroundWork::UserGroups, now);
            self.user_group_reads.groups.start(&workspace_id);
            let read = Self::read_user_groups_of(&client, &workspace_id, cx);
            self.user_group_reads.in_flight.insert(workspace_id, read);
        }
    }

    /// The Workspaces of the Session whose User groups are still to read, the one shown first,
    /// as its Mentions are drawn.
    fn workspaces_without_user_groups(&self) -> Vec<String> {
        let listed = match self.state() {
            SessionState::SignedIn {
                overview: Overview::Loaded(workspaces),
                ..
            } => workspaces.as_slice(),
            _ => &[],
        };
        let mut ids: Vec<String> = self.shown_workspace_id().into_iter().collect();
        for overview in listed {
            if !ids.contains(&overview.workspace.id) {
                ids.push(overview.workspace.id.clone());
            }
        }
        ids.retain(|id| self.user_group_reads.groups.to_read(id));
        ids
    }

    fn wait_for_user_groups(wait: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |session, cx| {
            cx.background_executor().timer(wait).await;
            session
                .update(cx, |session, cx| session.read_user_groups(cx))
                .ok();
        })
    }

    fn read_user_groups_of(
        client: &Arc<Client>,
        workspace_id: &str,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        // Background work: it leaves room in the rate limit to what the user looks at.
        let client = client.background();
        let workspace_id = workspace_id.to_owned();
        RuntimeBridge::load(
            async move {
                let groups = client.user_groups(&workspace_id).await;
                (workspace_id, groups)
            },
            Self::finish_user_groups,
            cx,
        )
    }

    fn finish_user_groups(
        &mut self,
        (workspace_id, result): (String, Result<Vec<UserGroup>, Error>),
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = &result {
            self.take_in_failure(error, cx);
        }
        // A Session that ended in the meantime has no User groups to keep.
        let SessionState::SignedIn { user, .. } = self.state() else {
            return;
        };
        let me = user.clone();
        self.user_group_reads.in_flight.remove(&workspace_id);
        let rate_limited = match &result {
            Err(Error::RateLimited { reset_at }) => Some(*reset_at),
            _ => None,
        };
        self.user_group_reads
            .groups
            .finish(&workspace_id, result, &me);
        // A rate-limited read leaves them unknown: the watch waits for the next one.
        if let Some(groups) = self.user_group_reads.groups.known_of(&workspace_id) {
            self.watch_user_groups(&workspace_id, groups, cx);
        }
        if let Some(reset_at) = rate_limited {
            self.background.rate_limited(reset_at, SystemTime::now());
            self.read_user_groups(cx);
        }
        cx.notify();
    }
}
