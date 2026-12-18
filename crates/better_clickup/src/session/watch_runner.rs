//! The runner of the watch for Notifications (ADR 0010), which the Session owns: it sends the
//! reads the [`Watch`] hands out, within the background budget, feeds the answers back, and puts
//! each Notification in the Inbox and on the desktop. It runs whether the window has the focus or
//! not, from the first overview of the Session to its end.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use clickup::{Client, Error, UserGroup};
use gpui_kit::{App, Context, Subscription, SystemNotification, SystemNotificationAction, Task};

use super::entity::Session;
use super::notification::{InSight, Notification, shows_on_desktop};
use super::selection::TaskToOpen;
use super::state::{Overview, SessionState};
use super::watch::{CaughtUp, LastWatch, Step, Watch, WatchRead, WatchReply};
use crate::inbox::Inbox;
use crate::preferences::Preferences;
use crate::services::RuntimeBridge;

/// The button of a desktop notification that marks it read without opening the app.
pub const MARK_AS_READ_ACTION: &str = "mark-as-read";

/// The tag of the one desktop notification that sums up the Notifications missed while the app
/// was closed; clicking it opens the Inbox.
pub const CAUGHT_UP_TAG: &str = "caught-up";

/// The watch of the Session, with its reads in flight.
#[derive(Default)]
pub(super) struct WatchRunner {
    /// None until the first overview of the Session has loaded.
    watch: Option<Watch>,
    /// The wait for room in the background budget or for the next cycle. Dropping it cancels it.
    wait: Option<Task<()>>,
    /// The reads in flight, by a number of their own. Dropping one cancels it.
    in_flight: HashMap<u64, Task<()>>,
    next_read: u64,
    /// Follows the Notifications switch of the Preferences, from the first overview of the
    /// Session.
    switch: Option<Subscription>,
    /// What the next launch catches up from, as the file of the last watch was last told.
    kept: LastWatch,
}

/// Tells what the user is looking at: the Task open in the window, while it has the focus, and
/// which of its Comments are in view.
pub(super) type TaskInSight = Box<dyn Fn(&mut App) -> Option<InSight>>;

/// What ClickUp answered to a read of the watch, with the read and its number.
type WatchAnswer = (u64, WatchRead, Result<WatchReply, Error>);

impl Session {
    /// Watches the Workspaces of the overview loaded, and starts the watch with the first one.
    pub(super) fn watch_workspaces(&mut self, cx: &mut Context<Self>) {
        let mut watch = self.watch.watch.take();
        let watched_before = std::mem::take(&mut self.watched_before);
        if let SessionState::SignedIn {
            user,
            overview: Overview::Loaded(workspaces),
            ..
        } = self.state()
        {
            let watch = watch
                .get_or_insert_with(|| Watch::new(user.clone()).catching_up_from(watched_before));
            watch.follow_workspaces(workspaces, SystemTime::now());
            // The User groups read before the watch began.
            for overview in workspaces {
                let id = &overview.workspace.id;
                if let Some(groups) = self.known_user_groups(id) {
                    watch.know_user_groups(id, groups);
                }
            }
        }
        self.watch.watch = watch;
        self.follow_notifications_switch(cx);
        self.step_watch(cx);
    }

    /// Asks `task_in_sight` what the user is looking at as a Notification comes: none shows on
    /// the desktop for a Comment that lands in view in the Task open in the focused window.
    pub fn look_for_task_in_sight(
        &mut self,
        task_in_sight: impl Fn(&mut App) -> Option<InSight> + 'static,
    ) {
        self.task_in_sight = Some(Box::new(task_in_sight));
    }

    /// Switches the watch as the Preferences say, now and each time they change, once per
    /// Session.
    fn follow_notifications_switch(&mut self, cx: &mut Context<Self>) {
        if self.watch.switch.is_some() {
            return;
        }
        let preferences = Preferences::global(cx);
        let on = preferences.read(cx).notifications_on();
        self.switch_notifications(on, cx);
        self.watch.switch = Some(cx.observe(&preferences, |session, preferences, cx| {
            let on = preferences.read(cx).notifications_on();
            session.switch_notifications(on, cx);
        }));
    }

    /// Carries the watch on from now once `on`; otherwise stops it, with its reads in flight.
    fn switch_notifications(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(watch) = self.watch.watch.as_mut() else {
            return;
        };
        if watch.is_switched_on() == on {
            return;
        }
        if on {
            watch.switch_on(SystemTime::now());
            self.step_watch(cx);
        } else {
            watch.switch_off();
            self.watch.wait = None;
            self.watch.in_flight.clear();
        }
    }

    /// Opens the Task of the Notification of the Comment `comment_id`, scrolled to that
    /// Comment, its thread unfolded for a reply, as the Command palette opens a Task, after
    /// showing its Workspace if another one is shown, and marks the Notification read. Nothing
    /// happens for a Notification the Inbox does not hold.
    pub fn open_notification(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        let inbox = Inbox::global(cx);
        let Some(notification) = inbox.read(cx).find(comment_id).cloned() else {
            return;
        };
        inbox.update(cx, |inbox, cx| inbox.mark_read(comment_id, cx));
        self.select_workspace(&notification.workspace_id, cx);
        let task = TaskToOpen {
            task_id: notification.task.id,
            comment_id: Some(notification.comment_id),
            thread_id: notification.thread_id,
        };
        self.open_comment(notification.task.list, task, cx);
    }

    /// Lets the watch know the User groups the Authorized User belongs to in `workspace_id`,
    /// which the cycles of that Workspace waited for.
    pub(super) fn watch_user_groups(
        &mut self,
        workspace_id: &str,
        groups: Rc<[UserGroup]>,
        cx: &mut Context<Self>,
    ) {
        let Some(watch) = self.watch.watch.as_mut() else {
            return;
        };
        watch.know_user_groups(workspace_id, groups);
        self.step_watch(cx);
    }

    /// Sends the reads the budget has room for, then waits for room, for the next cycle or for
    /// an answer.
    fn step_watch(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client() else {
            return;
        };
        self.keep_last_watch(cx);
        loop {
            let Some(watch) = self.watch.watch.as_mut() else {
                return;
            };
            match watch.next_step(&mut self.background, SystemTime::now()) {
                Step::Send(read) => self.send_watch_read(read, &client, cx),
                Step::Wait(wait) => {
                    self.watch.wait = Some(Self::wait_for_watch(wait, cx));
                    return;
                }
                Step::Idle => {
                    self.watch.wait = None;
                    return;
                }
            }
        }
    }

    fn wait_for_watch(wait: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |session, cx| {
            cx.background_executor().timer(wait).await;
            session
                .update(cx, |session, cx| session.step_watch(cx))
                .ok();
        })
    }

    /// Asks ClickUp for `read`, as background work that leaves room to what the user looks at.
    fn send_watch_read(&mut self, read: WatchRead, client: &Client, cx: &mut Context<Self>) {
        let client = client.background();
        let number = self.watch.next_read;
        self.watch.next_read += 1;
        let load = RuntimeBridge::load(
            async move {
                let answer = ask(&client, &read).await;
                (number, read, answer)
            },
            Self::finish_watch_read,
            cx,
        );
        self.watch.in_flight.insert(number, load);
    }

    fn finish_watch_read(&mut self, (number, read, answer): WatchAnswer, cx: &mut Context<Self>) {
        self.watch.in_flight.remove(&number);
        if let Err(error) = &answer {
            self.take_in_failure(error, cx);
        }
        // A Session that ended in the meantime watches nothing.
        let Some(watch) = self.watch.watch.as_mut() else {
            return;
        };
        let notifications =
            watch.take_answer(read, answer, &mut self.background, SystemTime::now());
        let caught_up = watch.take_caught_up();
        self.deliver(notifications, cx);
        if let Some(caught_up) = caught_up {
            self.deliver_caught_up(caught_up, cx);
        }
        self.step_watch(cx);
    }

    /// Puts each of `notifications` in the Inbox and on the desktop, unless its Comment lands in
    /// view in the Task in sight: that one is seen already, so it enters the Inbox read.
    fn deliver(&mut self, notifications: Vec<Notification>, cx: &mut Context<Self>) {
        if notifications.is_empty() {
            return;
        }
        let task_in_sight = self.task_in_sight.as_ref().and_then(|sight| sight(cx));
        let inbox = Inbox::global(cx);
        for notification in notifications {
            if shows_on_desktop(&notification, task_in_sight.as_ref()) {
                show_on_desktop(&notification, cx);
                inbox.update(cx, |inbox, cx| inbox.add(notification, cx));
            } else {
                inbox.update(cx, |inbox, cx| inbox.add_read(notification, cx));
            }
        }
    }

    /// Delivers the Notifications missed while the app was closed: a few one by one, more as
    /// one summary desktop notification, with all of them unread in the Inbox, even one of the
    /// Task in sight, since it was written while the app was closed.
    fn deliver_caught_up(&mut self, caught_up: CaughtUp, cx: &mut Context<Self>) {
        if caught_up.shows_as_summary() {
            show_caught_up_summary(caught_up.notifications.len(), cx);
        } else {
            let task_in_sight = self.task_in_sight.as_ref().and_then(|sight| sight(cx));
            for notification in &caught_up.notifications {
                if shows_on_desktop(notification, task_in_sight.as_ref()) {
                    show_on_desktop(notification, cx);
                }
            }
        }
        let inbox = Inbox::global(cx);
        for notification in caught_up.notifications {
            inbox.update(cx, |inbox, cx| inbox.add(notification, cx));
        }
    }

    /// Keeps what the next launch catches up from, when the watch last watched each Workspace
    /// and the Tasks it follows, when that changed since it was last kept.
    fn keep_last_watch(&mut self, cx: &mut Context<Self>) {
        let Some(watch) = self.watch.watch.as_ref() else {
            return;
        };
        let last_watch = watch.last_watch();
        if last_watch != self.watch.kept {
            self.last_watch.keep(&last_watch, cx);
            self.watch.kept = last_watch;
        }
    }
}

/// Shows `notification` as a desktop notification tagged with its Comment, with a button that
/// marks it read.
fn show_on_desktop(notification: &Notification, cx: &mut Context<Session>) {
    cx.show_system_notification(SystemNotification {
        tag: notification.comment_id.clone().into(),
        title: notification.title().into(),
        body: notification.body().into(),
        actions: vec![SystemNotificationAction {
            id: MARK_AS_READ_ACTION.into(),
            label: "Mark as read".into(),
        }],
    });
}

/// Shows one desktop notification for the `count` Notifications missed while the app was
/// closed, whose click opens the Inbox.
fn show_caught_up_summary(count: usize, cx: &mut Context<Session>) {
    cx.show_system_notification(SystemNotification {
        tag: CAUGHT_UP_TAG.into(),
        title: format!("{count} notifications while you were away").into(),
        body: "Open the Inbox to go through them.".into(),
        actions: Vec::new(),
    });
}

/// Asks `client` for `read`.
async fn ask(client: &Client, read: &WatchRead) -> Result<WatchReply, Error> {
    match read {
        WatchRead::UpdatedTasks {
            workspace_id,
            since,
            page,
        } => client
            .workspace_tasks_updated_since(workspace_id, *since, *page)
            .await
            .map(WatchReply::UpdatedTasks),
        WatchRead::NewestComments { task, .. } => client
            .newest_comments(&task.id)
            .await
            .map(WatchReply::NewestComments),
        WatchRead::Replies { comment_id, .. } => client
            .comment_replies(comment_id)
            .await
            .map(WatchReply::Replies),
    }
}
