//! The Session: how a sign-in gets its credential, the one entity that owns the sign-in state,
//! and the states views read from it.

mod background_budget;
mod entity;
mod kept_task;
mod last_list;
mod last_watch;
mod list_filters;
mod notification;
mod recent_items;
mod refusal;
mod restore;
mod selection;
mod sign_in;
mod space_contents;
mod space_loads;
mod state;
mod user_group_reads;
mod user_groups;
mod watch;
mod watch_runner;

pub use background_budget::{BackgroundWork, Slot};
pub use entity::{FolderOpened, InboxOpened, ListOpened, Revealed, Session};
pub use kept_task::{decode_watched_task, encode_watched_task};
pub use last_list::last_list_file;
pub use last_watch::last_watch_file;
pub use list_filters::{Criterion, Filter, change_filter};
#[cfg(test)]
pub use notification::WatchedTask;
pub use notification::{InSight, Notification, NotificationKind};
pub use refusal::ends_session;
pub use selection::{SelectedFolder, SelectedList, Selection, SidebarRow};
pub use sign_in::{SignInError, SignInMethod};
pub use state::{Overview, SessionState, SpaceContentState};
pub use watch_runner::{CAUGHT_UP_TAG, MARK_AS_READ_ACTION};
