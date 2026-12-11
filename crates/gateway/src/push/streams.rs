//! The streams of Change notices open on the Gateway, by user and Workspace.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use tokio::sync::broadcast;

use clickup::ChangeNotice;

/// How many Change notices a stream may fall behind by. One that falls further is ended, so that
/// its client reconnects and loads the board again rather than miss a change.
const STREAM_BACKLOG: usize = 64;

/// The streams open, one channel per user and Workspace that every stream of that user and
/// Workspace listens to.
#[derive(Default)]
pub(crate) struct Streams {
    channels: Mutex<HashMap<StreamKey, broadcast::Sender<ChangeNotice>>>,
}

/// The user and the Workspace a stream is open for.
#[derive(PartialEq, Eq, Hash)]
struct StreamKey {
    user_id: String,
    workspace_id: String,
}

impl Streams {
    /// Opens a stream of the Change notices of `user_id` in `workspace_id`.
    pub(crate) fn subscribe(
        &self,
        user_id: &str,
        workspace_id: &str,
    ) -> broadcast::Receiver<ChangeNotice> {
        let key = StreamKey {
            user_id: user_id.to_owned(),
            workspace_id: workspace_id.to_owned(),
        };
        let mut channels = self.channels.lock().unwrap_or_else(PoisonError::into_inner);
        channels
            .entry(key)
            .or_insert_with(|| broadcast::channel(STREAM_BACKLOG).0)
            .subscribe()
    }

    /// Whether a stream is open for `user_id` in `workspace_id`.
    pub(crate) fn is_open(&self, user_id: &str, workspace_id: &str) -> bool {
        let key = StreamKey {
            user_id: user_id.to_owned(),
            workspace_id: workspace_id.to_owned(),
        };
        let channels = self.channels.lock().unwrap_or_else(PoisonError::into_inner);
        channels
            .get(&key)
            .is_some_and(|channel| channel.receiver_count() > 0)
    }

    /// Ends every stream open for `user_id`, in any Workspace: their clients open them again.
    pub(crate) fn end_streams_of(&self, user_id: &str) {
        let mut channels = self.channels.lock().unwrap_or_else(PoisonError::into_inner);
        // Dropping the sender of a channel ends every stream listening to it.
        channels.retain(|key, _| key.user_id != user_id);
    }

    /// Sends `notice` on every stream open for `user_id` in `workspace_id`.
    pub(crate) fn send(&self, user_id: &str, workspace_id: &str, notice: ChangeNotice) {
        let key = StreamKey {
            user_id: user_id.to_owned(),
            workspace_id: workspace_id.to_owned(),
        };
        let mut channels = self.channels.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(channel) = channels.get(&key) else {
            return;
        };
        if channel.send(notice).is_err() {
            // Every stream of the channel is closed: forget it.
            channels.remove(&key);
        }
    }
}
