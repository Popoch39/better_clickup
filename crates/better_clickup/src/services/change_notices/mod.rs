//! The stream of Change notices of the Workspace in use: one entity that keeps it open for as
//! long as a Session is signed in, moves it to the Workspace the user switches to, and tells
//! whoever subscribes when it comes up, each notice, and when it drops.

mod backoff;
mod connection;

use std::sync::Arc;

use clickup::{ChangeNotice, Client};
use gpui_kit::{Context, EventEmitter, Task};

use super::RuntimeBridge;

/// What the stream of Change notices says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeNoticeEvent {
    /// The stream is open: notices arrive from now on.
    Up,
    /// A Task or a Comment changed in ClickUp.
    Notice(ChangeNotice),
    /// The stream dropped: notices are missed until it is up again.
    Down,
}

/// The stream of Change notices of the Workspace in use, if one is.
#[derive(Default)]
pub struct ChangeNoticeStream {
    followed: Option<Followed>,
    /// Whether the stream is open.
    up: bool,
}

/// The Workspace whose stream is followed, with the client of the Session that follows it.
struct Followed {
    workspace_id: String,
    client: Arc<Client>,
    /// Follows the stream on the network; dropping it closes the stream.
    _connection: Task<()>,
}

impl EventEmitter<ChangeNoticeEvent> for ChangeNoticeStream {}

impl ChangeNoticeStream {
    /// Whether the stream is open, so that notices arrive.
    pub fn is_up(&self) -> bool {
        self.up
    }

    /// Follows the stream of the Workspace `workspace_id` with `client`, in place of the one
    /// followed so far, or none. Following the same Workspace with the same client again keeps
    /// the stream as it is.
    pub fn follow(&mut self, workspace: Option<(&str, &Arc<Client>)>, cx: &mut Context<Self>) {
        let followed = self
            .followed
            .as_ref()
            .map(|followed| (followed.workspace_id.as_str(), &followed.client));
        let same = match (followed, workspace) {
            (Some((followed_id, followed_client)), Some((workspace_id, client))) => {
                followed_id == workspace_id && Arc::ptr_eq(followed_client, client)
            }
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.followed =
            workspace.map(|(workspace_id, client)| Self::open(workspace_id, client, cx));
        if self.up {
            self.take_in(ChangeNoticeEvent::Down, cx);
        }
    }

    fn open(workspace_id: &str, client: &Arc<Client>, cx: &mut Context<Self>) -> Followed {
        let (workspace_id, client) = (workspace_id.to_owned(), Arc::clone(client));
        let (followed_id, followed_client) = (workspace_id.clone(), Arc::clone(&client));
        Followed {
            workspace_id,
            client,
            _connection: RuntimeBridge::stream(
                |events| connection::follow(followed_client, followed_id, events),
                Self::take_in,
                cx,
            ),
        }
    }

    /// Notes whether the stream is up, and tells the subscribers `event`.
    fn take_in(&mut self, event: ChangeNoticeEvent, cx: &mut Context<Self>) {
        match event {
            ChangeNoticeEvent::Up => self.up = true,
            ChangeNoticeEvent::Down => self.up = false,
            ChangeNoticeEvent::Notice(_) => {}
        }
        cx.emit(event);
    }
}
