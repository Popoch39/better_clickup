//! The loads of the content of the Spaces of the Workspace shown, which the Session runs: in the
//! background once the overview is loaded, a few at a time and within the share of the rate limit
//! the background work is left, and at once for a Space the user wants to see.
//! [`SpaceContents`] decides which load starts when.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use clickup::{Client, Error, SpaceContent};
use gpui_kit::{Context, Task};

use super::background_budget::{BackgroundWork, Slot};
use super::entity::Session;
use super::space_contents::{NextLoad, SpaceContents};
use super::state::{SessionState, SpaceContentState};
use crate::services::RuntimeBridge;

/// The content of the Spaces of the Workspace shown, with the loads that bring it.
#[derive(Default)]
pub(super) struct SpaceLoads {
    /// Loaded in the background once the overview is, and kept until another Workspace is
    /// shown, the overview is reloaded or the Session ends.
    contents: SpaceContents,
    /// The loads in flight, by Space. Dropping one cancels it and discards its result.
    in_flight: HashMap<String, Task<()>>,
    /// The wait for the next background load, while the rate limit leaves it no room.
    wait: Option<Task<()>>,
}

impl Session {
    /// The content of the Space of this identifier, as far as it is loaded. None for a Space of
    /// another Workspace than the one shown, and until the overview is loaded.
    pub fn space_content(&self, space_id: &str) -> Option<&SpaceContentState> {
        self.space_loads.contents.state(space_id)
    }

    /// Loads the content of every Space of the Workspace shown in the background, in place of
    /// what was loaded. The Spaces the sidebar shows expanded come first.
    pub(super) fn load_space_contents(&mut self, cx: &mut Context<Self>) {
        self.drop_space_contents();
        let SessionState::SignedIn { selection, .. } = self.state() else {
            return;
        };
        let spaces = self
            .shown_workspace()
            .and_then(|shown| shown.spaces.as_deref().ok())
            .unwrap_or_default();
        let (expanded, collapsed): (Vec<_>, Vec<_>) = spaces
            .iter()
            .map(|space| space.id.clone())
            .partition(|space_id| selection.is_space_expanded(space_id));
        self.space_loads
            .contents
            .queue(expanded.into_iter().chain(collapsed));
        self.start_space_loads(cx);
    }

    /// Drops the content of every Space, with the loads in flight.
    pub(super) fn drop_space_contents(&mut self) {
        self.space_loads = SpaceLoads::default();
        self.note_space_loads_running();
    }

    /// Loads the content of a Space the user wants to see without waiting for its turn, unless
    /// it is loaded or loading already. It is not background work: it leaves the share of the
    /// background alone.
    pub(super) fn load_space_content_now(&mut self, space_id: &str, cx: &mut Context<Self>) {
        let Some(client) = self.client() else {
            return;
        };
        if self.space_loads.contents.load_now(space_id, Instant::now()) {
            let load = Self::load_space_content(&client, space_id, cx);
            self.space_loads.in_flight.insert(space_id.to_owned(), load);
        }
        self.note_space_loads_running();
    }

    /// Starts the background loads that can start now, and comes back for the others once the
    /// rate limit leaves them room. A load that ends comes back here too.
    fn start_space_loads(&mut self, cx: &mut Context<Self>) {
        if let Some(client) = self.client() {
            self.start_waiting_space_loads(&client, cx);
        }
        self.note_space_loads_running();
    }

    fn start_waiting_space_loads(&mut self, client: &Arc<Client>, cx: &mut Context<Self>) {
        while self.space_loads.contents.has_load_to_start() {
            // The walk through the Tasks gives way to the content of the Spaces, not the
            // other way round: only a full budget or a rate limit holds a Space back.
            let slot = self
                .background
                .slot(BackgroundWork::SpaceContent, SystemTime::now());
            if let Slot::Wait(wait) = slot {
                self.space_loads.wait = Some(Self::wait_for_space_loads(wait, cx));
                return;
            }
            match self.space_loads.contents.next_load(Instant::now()) {
                NextLoad::Start(space_id) => {
                    self.background
                        .spend(BackgroundWork::SpaceContent, SystemTime::now());
                    let load = Self::load_space_content(client, &space_id, cx);
                    self.space_loads.in_flight.insert(space_id, load);
                }
                NextLoad::WaitUntil(until) => {
                    let wait = until.saturating_duration_since(Instant::now());
                    self.space_loads.wait = Some(Self::wait_for_space_loads(wait, cx));
                    return;
                }
                NextLoad::Nothing => return,
            }
        }
    }

    fn wait_for_space_loads(wait: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |session, cx| {
            cx.background_executor().timer(wait).await;
            session
                .update(cx, |session, cx| session.start_space_loads(cx))
                .ok();
        })
    }

    /// Tells the background budget whether the content of the Spaces loads, which the walk
    /// through the Tasks gives way to.
    fn note_space_loads_running(&mut self) {
        let running = self.space_loads.contents.is_loading();
        self.background.set_space_loads_running(running);
    }

    fn load_space_content(
        client: &Arc<Client>,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        // Background work: it leaves room in the rate limit to what the user looks at.
        let client = client.background();
        let space_id = space_id.to_owned();
        RuntimeBridge::load(
            async move {
                let content = client.space_content(&space_id).await;
                (space_id, content)
            },
            Self::finish_space_content,
            cx,
        )
    }

    pub(super) fn finish_space_content(
        &mut self,
        (space_id, result): (String, Result<SpaceContent, Error>),
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = &result {
            self.take_in_failure(error, cx);
        }
        self.space_loads.in_flight.remove(&space_id);
        // A rate limit holds the rest of the background work back too: the walk included.
        if let Err(Error::RateLimited { reset_at }) = &result {
            self.background.rate_limited(*reset_at, SystemTime::now());
        }
        self.space_loads.contents.finish(&space_id, result);
        // The load that ended leaves its place to the next one.
        self.start_space_loads(cx);
        cx.notify();
    }
}
