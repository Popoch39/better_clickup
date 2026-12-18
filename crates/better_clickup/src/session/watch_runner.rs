//! The runner of the watch for Notifications (ADR 0010), which the Session owns: it sends the
//! reads the [`Watch`] hands out, within the background budget, feeds the answers back, and shows
//! each Notification as a desktop notification. It runs whether the window has the focus or not,
//! from the first overview of the Session to its end.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use clickup::{Client, Error, UserGroup};
use gpui_kit::{App, Context, Subscription, SystemNotification, Task};

use super::entity::Session;
use super::notification::Notification;
use super::state::{Overview, SessionState};
use super::watch::{Step, Watch, WatchRead, WatchReply, shows_on_desktop};
use crate::preferences::Preferences;
use crate::services::RuntimeBridge;

/// How many of the Notifications shown last are kept to open their Task from a click.
const SHOWN_KEPT: usize = 100;

/// The watch of the Session, with its reads in flight and the Notifications it showed.
#[derive(Default)]
pub(super) struct WatchRunner {
    /// None until the first overview of the Session has loaded.
    watch: Option<Watch>,
    /// The wait for room in the background budget or for the next cycle. Dropping it cancels it.
    wait: Option<Task<()>>,
    /// The reads in flight, by a number of their own. Dropping one cancels it.
    in_flight: HashMap<u64, Task<()>>,
    next_read: u64,
    /// The Notifications shown last, the oldest first, to open the Task of the one clicked.
    shown: VecDeque<Notification>,
    /// Follows the Notifications switch of the Preferences, from the first overview of the
    /// Session.
    switch: Option<Subscription>,
    /// The thread to unfold in the Task opened from a Notification about a reply: the Task and
    /// the Comment whose thread it is.
    thread_to_unfold: Option<(String, String)>,
}

/// Tells which Task the user is looking at: the one open in the window, while it has the focus.
pub(super) type TaskInSight = Box<dyn Fn(&mut App) -> Option<String>>;

/// What ClickUp answered to a read of the watch, with the read and its number.
type WatchAnswer = (u64, WatchRead, Result<WatchReply, Error>);

impl Session {
    /// Watches the Workspaces of the overview loaded, and starts the watch with the first one.
    pub(super) fn watch_workspaces(&mut self, cx: &mut Context<Self>) {
        let mut watch = self.watch.watch.take();
        if let SessionState::SignedIn {
            user,
            overview: Overview::Loaded(workspaces),
            ..
        } = self.state()
        {
            watch
                .get_or_insert_with(|| Watch::new(user.clone()))
                .follow_workspaces(workspaces, SystemTime::now());
        }
        self.watch.watch = watch;
        self.follow_notifications_switch(cx);
        self.step_watch(cx);
    }

    /// Asks `task_in_sight` which Task the user is looking at as a Notification comes: none
    /// shows on the desktop for a Comment of that Task.
    pub fn look_for_task_in_sight(
        &mut self,
        task_in_sight: impl Fn(&mut App) -> Option<String> + 'static,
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

    /// Opens the Task of the Notification of the Comment `comment_id`, as the Command palette
    /// opens a Task, after showing its Workspace if another one is shown. Nothing happens for a
    /// Notification this Session did not show.
    pub fn open_notification(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        let Some(notification) = self
            .watch
            .shown
            .iter()
            .find(|shown| shown.comment_id == comment_id)
            .cloned()
        else {
            return;
        };
        self.watch.thread_to_unfold = notification
            .thread_id
            .map(|thread_id| (notification.task.id.clone(), thread_id));
        self.select_workspace(&notification.workspace_id, cx);
        self.open_task(notification.task.list, &notification.task.id, cx);
    }

    /// The Comment whose thread to unfold in the Task `task_id` as it opens from a Notification
    /// about a reply, handed over once.
    pub fn take_thread_to_unfold(&mut self, task_id: &str) -> Option<String> {
        let (task, thread_id) = self.watch.thread_to_unfold.take()?;
        (task == task_id).then_some(thread_id)
    }

    /// Lets the watch know the User groups the Authorized User belongs to in `workspace_id`.
    pub(super) fn watch_user_groups(&mut self, workspace_id: &str, groups: Rc<[UserGroup]>) {
        if let Some(watch) = self.watch.watch.as_mut() {
            watch.know_user_groups(workspace_id, groups);
        }
    }

    /// Sends the reads the budget has room for, then waits for room, for the next cycle or for
    /// an answer.
    fn step_watch(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client() else {
            return;
        };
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
        if !notifications.is_empty() {
            let task_in_sight = self.task_in_sight.as_ref().and_then(|sight| sight(cx));
            for notification in notifications {
                if shows_on_desktop(&notification, task_in_sight.as_deref()) {
                    self.show_on_desktop(notification, cx);
                }
            }
        }
        self.step_watch(cx);
    }

    /// Shows `notification` as a desktop notification tagged with its Comment, and keeps it to
    /// open its Task once clicked.
    fn show_on_desktop(&mut self, notification: Notification, cx: &mut Context<Self>) {
        cx.show_system_notification(SystemNotification {
            tag: notification.comment_id.clone().into(),
            title: notification.title().into(),
            body: notification.body().into(),
            actions: Vec::new(),
        });
        if self.watch.shown.len() == SHOWN_KEPT {
            self.watch.shown.pop_front();
        }
        self.watch.shown.push_back(notification);
    }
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
