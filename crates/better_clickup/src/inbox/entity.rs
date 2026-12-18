//! The entity of the Inbox, one for the application: the watch adds to it, and the rail, the
//! Inbox page and the desktop notifications read and change it. Each change is written to the
//! file off the UI thread.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};

use super::entries::{InboxEntries, InboxEntry};
use super::file::{encode, inbox_file, read_inbox};
use crate::services::write_atomically;
use crate::session::Notification;

pub struct Inbox {
    entries: InboxEntries,
    /// Where the Inbox is kept across launches; nowhere without a configuration folder.
    file: Option<PathBuf>,
    /// The change of the file in flight. The next change waits for it, so that the file ends as
    /// the last change left it.
    change: Option<Task<()>>,
}

/// The Inbox of the application.
struct GlobalInbox(Entity<Inbox>);

impl Global for GlobalInbox {}

impl Inbox {
    /// Starts the Inbox with what its file kept, once, at startup. A file that is missing or
    /// does not read starts it empty.
    pub fn install(cx: &mut App) {
        let file = inbox_file(|name| std::env::var(name).ok());
        Self::install_from(file, cx);
    }

    /// Starts the Inbox with what `file` kept, and keeps its changes in it.
    fn install_from(file: Option<PathBuf>, cx: &mut App) -> Entity<Self> {
        let kept = file.as_deref().map(read_inbox).unwrap_or_default();
        let inbox = cx.new(|_| Self {
            entries: InboxEntries::of(kept, SystemTime::now()),
            file,
            change: None,
        });
        cx.set_global(GlobalInbox(inbox.clone()));
        inbox
    }

    /// The Inbox of the application. Where it was not installed, as in a test, it starts empty
    /// and is kept nowhere.
    pub fn global(cx: &mut App) -> Entity<Self> {
        match cx.try_global::<GlobalInbox>() {
            Some(GlobalInbox(inbox)) => inbox.clone(),
            None => Self::install_from(None, cx),
        }
    }

    /// The Notifications, the newest first.
    pub fn entries(&self) -> &[InboxEntry] {
        self.entries.entries()
    }

    /// The Notification of the Comment `comment_id`, when the Inbox holds it.
    pub fn find(&self, comment_id: &str) -> Option<&Notification> {
        self.entries
            .find(comment_id)
            .map(|entry| &entry.notification)
    }

    /// How many Notifications the user has not read.
    pub fn unread_count(&self) -> usize {
        self.entries.unread_count()
    }

    /// Adds `notification`, unread, and keeps it. A Comment lands once.
    pub fn add(&mut self, notification: Notification, cx: &mut Context<Self>) {
        self.take_in(notification, false, cx);
    }

    /// Adds `notification`, read already, as for a Comment of the Task the user is looking at,
    /// and keeps it. A Comment lands once.
    pub fn add_read(&mut self, notification: Notification, cx: &mut Context<Self>) {
        self.take_in(notification, true, cx);
    }

    fn take_in(&mut self, notification: Notification, read: bool, cx: &mut Context<Self>) {
        let entry = InboxEntry { notification, read };
        if self.entries.add(entry, SystemTime::now()) {
            self.save(cx);
            cx.notify();
        }
    }

    /// Marks the Notification of the Comment `comment_id` read, and takes its desktop
    /// notification away, where the platform can.
    pub fn mark_read(&mut self, comment_id: &str, cx: &mut Context<Self>) {
        if self.entries.mark_read(comment_id) {
            cx.dismiss_system_notification(comment_id).detach();
            self.save(cx);
            cx.notify();
        }
    }

    /// Marks every Notification read, and takes their desktop notifications away.
    pub fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        let newly_read = self.entries.mark_all_read();
        if newly_read.is_empty() {
            return;
        }
        for comment_id in &newly_read {
            cx.dismiss_system_notification(comment_id).detach();
        }
        self.save(cx);
        cx.notify();
    }

    /// Empties the Inbox and deletes its file, as the Session it was read with ends.
    pub fn forget(&mut self, cx: &mut Context<Self>) {
        self.entries = InboxEntries::default();
        self.change(cx, forget_file);
        cx.notify();
    }

    /// Writes the Inbox to the file, off the UI thread.
    fn save(&mut self, cx: &App) {
        let content = encode(self.entries.entries());
        self.change(cx, move |path| {
            if let Err(error) = write_atomically(path, &content) {
                eprintln!("Could not keep the Inbox in {}: {error}", path.display());
            }
        });
    }

    /// Runs `work` on the file off the UI thread, once the change in flight is done.
    fn change(&mut self, cx: &App, work: impl FnOnce(&Path) + Send + 'static) {
        let Some(path) = self.file.clone() else {
            return;
        };
        let previous = self.change.take();
        self.change = Some(cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            work(&path);
        }));
    }
}

/// Deletes the file at `path`; one already gone is fine.
fn forget_file(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => eprintln!("Could not forget the Inbox in {}: {error}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::inbox::entries::fixtures::mention;
    use crate::services::TestFolder;

    /// The Comments of the Notifications the next launch finds in `file`, with whether each is
    /// read.
    fn next_launch(file: PathBuf) -> Vec<(String, bool)> {
        let cx = TestAppContext::single();
        cx.update(|cx| {
            Inbox::install_from(Some(file), cx)
                .read(cx)
                .entries()
                .iter()
                .map(|entry| (entry.notification.comment_id.clone(), entry.read))
                .collect()
        })
    }

    #[test]
    fn the_next_launch_has_the_notifications_and_what_was_read() {
        let folder = TestFolder::new("inbox-next-launch");
        let file = folder.path().join("inbox.json");
        let mut cx = TestAppContext::single();
        let inbox = cx.update(|cx| Inbox::install_from(Some(file.clone()), cx));
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());

        inbox.update(&mut cx, |inbox, cx| {
            inbox.add(mention("c1", now - 20), cx);
            inbox.add(mention("c2", now - 10), cx);
            inbox.mark_read("c1", cx);
        });
        cx.run_until_parked();

        assert_eq!(
            next_launch(file),
            [("c2".to_owned(), false), ("c1".to_owned(), true)]
        );
    }

    #[test]
    fn forgetting_the_inbox_leaves_nothing_for_the_next_launch() {
        let folder = TestFolder::new("inbox-forget");
        let file = folder.path().join("inbox.json");
        let mut cx = TestAppContext::single();
        let inbox = cx.update(|cx| Inbox::install_from(Some(file.clone()), cx));
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());

        inbox.update(&mut cx, |inbox, cx| {
            inbox.add(mention("c1", now), cx);
            inbox.forget(cx);
        });
        cx.run_until_parked();

        assert_eq!(inbox.read_with(&cx, |inbox, _| inbox.entries().len()), 0);
        assert_eq!(next_launch(file), []);
    }
}
