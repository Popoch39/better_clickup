//! What leaving the app or the Session does first: every archive and deletion still waiting for
//! its Undo toast to close is sent to ClickUp, and the app waits for ClickUp to answer, for a
//! few seconds at most, before it goes on (ADR 0011).

use std::path::PathBuf;

use gpui_kit::{App, Entity, Window};

use super::Toasts;
use crate::updates::UpdateCheck;

/// Keeps `window` open, as the user closes it, until every action waiting for its Undo toast is
/// sent and ClickUp answered it, or until the wait is too long; closes it at once when nothing
/// waits.
pub fn send_waiting_before_closing(window: &mut Window, cx: &mut App) {
    window.on_window_should_close(cx, |window, cx| {
        let toasts = Toasts::global(cx);
        let Some(answered) = toasts.update(cx, |toasts, cx| toasts.send_waiting(cx)) else {
            return true;
        };
        window
            .spawn(cx, async move |cx| {
                answered.await;
                // A window already gone has nothing left to close.
                cx.update(|window, _| window.remove_window()).ok();
            })
            .detach();
        false
    });
}

/// Sends every action waiting for its Undo toast as the app quits by a way it does not start
/// itself, such as the system ending the session: gpui gives the handlers of a quit
/// `SHUTDOWN_TIMEOUT` (200 ms) and offers no way to delay one, so ClickUp may not have answered
/// by then. The ways the app does start, closing its window and restarting into an update, wait
/// for ClickUp first instead, for a few seconds at most.
pub fn send_waiting_before_quitting(cx: &mut App) {
    cx.on_app_quit(|cx| {
        let toasts = Toasts::global(cx);
        let answered = toasts.update(cx, |toasts, cx| toasts.send_waiting(cx));
        async move {
            if let Some(answered) = answered {
                answered.await;
            }
        }
    })
    .detach();
}

/// Restarts into the release `check` installed once every action waiting for its Undo toast is
/// sent and ClickUp answered it, or once the wait is too long, as closing the window does: gpui
/// would wait only a moment for ClickUp. Nothing happens before a release is installed.
pub fn restart_into_update(check: &Entity<UpdateCheck>, cx: &mut App) {
    if let Some(path) = check.read(cx).restart_path() {
        restart_once_sent(path.to_owned(), cx);
    }
}

/// Restarts from the executable at `path` once every action waiting for its Undo toast is sent
/// and ClickUp answered it, or once the wait is too long.
fn restart_once_sent(path: PathBuf, cx: &mut App) {
    once_sent(cx, move |cx| {
        cx.set_restart_path(path);
        cx.restart();
    });
}

/// Runs `then` once every action waiting for its Undo toast is sent and ClickUp answered it, or
/// once the wait is too long; at once when nothing waits.
pub fn once_sent(cx: &mut App, then: impl FnOnce(&mut App) + 'static) {
    let toasts = Toasts::global(cx);
    match toasts.update(cx, |toasts, cx| toasts.send_waiting(cx)) {
        None => then(cx),
        Some(answered) => cx
            .spawn(async move |cx| {
                answered.await;
                cx.update(then);
            })
            .detach(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use clickup::{Client, Error};
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};

    use super::*;
    use crate::features::board::Removal;
    use crate::features::board::fixtures::task;
    use crate::features::toasts::{
        CommentDeletion, TaskRemoval, Toasts, sent_comment_deletions, sent_removals,
    };
    use crate::services::RuntimeBridge;

    /// A ClickUp URL nothing listens at, for the client the removals are sent with.
    const SILENT_CLICKUP_URL: &str = "http://127.0.0.1:9";
    /// Longer than the app ever waits for ClickUp before it goes on.
    const LONGEST_WAIT: Duration = Duration::from_secs(5);

    /// The toasts of an app whose requests never get an answer: a test replays ClickUp's answers
    /// with `finish_removal`.
    fn toasts(cx: &mut TestAppContext) -> Entity<Toasts> {
        cx.update(|cx| {
            RuntimeBridge::silent()
                .expect("the runtime starts")
                .install(cx);
            Toasts::global(cx)
        })
    }

    /// Shows the Undo toast of the archive of the Task `task_id` of the List 900.
    fn show_archive(toasts: &Entity<Toasts>, task_id: &str, cx: &mut TestAppContext) {
        toasts.update(cx, |toasts, cx| {
            toasts.show_removal(archive_of(task_id), cx)
        });
    }

    /// The archive of the Task `task_id` of the List 900.
    fn archive_of(task_id: &str) -> TaskRemoval {
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let tasks = vec![task(task_id, "to do", 1.)];
        TaskRemoval::new(Removal::Archive, "900", tasks, Arc::new(client))
    }

    /// Asks to go on once what waits is sent, and returns whether the app went on yet.
    fn go_on(cx: &mut TestAppContext) -> Rc<Cell<bool>> {
        let went_on = Rc::new(Cell::new(false));
        let flag = Rc::clone(&went_on);
        cx.update(|cx| once_sent(cx, move |_| flag.set(true)));
        went_on
    }

    /// Where the update the tests restart into is installed.
    const UPDATE_PATH: &str = "/opt/better-clickup/better-clickup";

    /// Asks to restart into the update at [`UPDATE_PATH`] once what waits is sent, and returns
    /// where the app restarted from, once it did.
    fn restart(cx: &mut TestAppContext) -> Rc<RefCell<Option<PathBuf>>> {
        let restarted = Rc::new(RefCell::new(None));
        let told = Rc::clone(&restarted);
        let asked = cx.expect_restart();
        cx.spawn(|_| async move {
            if let Ok((path, _)) = asked.await {
                *told.borrow_mut() = path;
            }
        })
        .detach();
        cx.update(|cx| restart_once_sent(PathBuf::from(UPDATE_PATH), cx));
        cx.run_until_parked();
        restarted
    }

    fn sent(cx: &mut TestAppContext) -> Vec<String> {
        cx.update(sent_removals)
    }

    /// A window that sends what waits before it closes, in an app whose requests never get an
    /// answer.
    fn closing_window(cx: &mut TestAppContext) -> (Entity<Toasts>, &mut VisualTestContext) {
        let toasts = toasts(cx);
        let window = cx.add_empty_window();
        window.update(send_waiting_before_closing);
        (toasts, window)
    }

    #[test]
    fn with_nothing_waiting_the_window_closes_at_once() {
        let mut cx = TestAppContext::single();
        let (_, window) = closing_window(&mut cx);

        assert!(window.simulate_close());
    }

    #[test]
    fn the_window_stays_open_until_clickup_answered_what_waits() {
        let mut cx = TestAppContext::single();
        let app = cx.clone();
        let (toasts, window) = closing_window(&mut cx);
        toasts.update(window, |toasts, cx| {
            toasts.show_removal(archive_of("a"), cx);
        });

        assert!(!window.simulate_close());
        assert_eq!(window.update(|_, cx| sent_removals(cx)), ["a"]);
        toasts.update(window, |toasts, cx| toasts.finish_removal("a", Ok(()), cx));
        window.run_until_parked();

        assert!(app.windows().is_empty());
    }

    #[test]
    fn quitting_sends_what_waits() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        cx.update(send_waiting_before_quitting);
        show_archive(&toasts, "a", &mut cx);

        cx.quit();

        assert_eq!(sent(&mut cx), ["a"]);
    }

    #[test]
    fn with_nothing_waiting_the_app_restarts_into_the_update_at_once() {
        let mut cx = TestAppContext::single();
        toasts(&mut cx);

        let restarted = restart(&mut cx);

        assert_eq!(*restarted.borrow(), Some(PathBuf::from(UPDATE_PATH)));
    }

    #[test]
    fn restarting_waits_for_clickup_to_answer_what_waits() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);

        let restarted = restart(&mut cx);
        assert_eq!(sent(&mut cx), ["a"]);
        assert!(restarted.borrow().is_none());
        toasts.update(&mut cx, |toasts, cx| toasts.finish_removal("a", Ok(()), cx));
        cx.run_until_parked();

        assert!(restarted.borrow().is_some());
    }

    #[test]
    fn restarting_goes_on_without_an_answer_after_a_few_seconds() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        let restarted = restart(&mut cx);

        cx.executor().advance_clock(LONGEST_WAIT);
        cx.run_until_parked();

        assert!(restarted.borrow().is_some());
    }

    #[test]
    fn with_nothing_waiting_the_app_goes_on_at_once() {
        let mut cx = TestAppContext::single();
        toasts(&mut cx);

        let went_on = go_on(&mut cx);

        assert!(went_on.get());
    }

    #[test]
    fn an_archive_waiting_for_its_undo_toast_is_sent_first() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);

        let went_on = go_on(&mut cx);

        assert_eq!(sent(&mut cx), ["a"]);
        assert!(!went_on.get());
        assert!(toasts.read_with(&cx, |toasts, _| toasts.toasts().is_empty()));
    }

    #[test]
    fn the_app_goes_on_once_clickup_answered() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        show_archive(&toasts, "b", &mut cx);
        let went_on = go_on(&mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.finish_removal("a", Ok(()), cx));
        cx.run_until_parked();
        assert!(!went_on.get());
        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_removal("b", Err(Error::Unauthorized), cx);
        });
        cx.run_until_parked();

        assert!(went_on.get());
    }

    /// Shows the Undo toast of the deletion of the Comment `comment_id` of the Task "a".
    fn show_comment_deletion(toasts: &Entity<Toasts>, comment_id: &str, cx: &mut TestAppContext) {
        let client = Client::with_personal_api_token("pk_test", Some(SILENT_CLICKUP_URL))
            .expect("the client builds");
        let comment = clickup::Comment {
            id: comment_id.to_owned(),
            author: crate::features::board::fixtures::user("183", "Maya Chen"),
            date: None,
            text: "On it.".to_owned(),
            reply_count: 0,
            images: Vec::new(),
        };
        let deletion = CommentDeletion::new("900", "a", comment, Arc::new(client));
        toasts.update(cx, |toasts, cx| toasts.show_comment_deletion(deletion, cx));
    }

    #[test]
    fn a_comment_deletion_waiting_is_sent_and_answered_first() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        show_comment_deletion(&toasts, "c1", &mut cx);
        let went_on = go_on(&mut cx);
        assert_eq!(cx.update(sent_comment_deletions), ["c1"]);

        toasts.update(&mut cx, |toasts, cx| toasts.finish_removal("a", Ok(()), cx));
        cx.run_until_parked();
        assert!(!went_on.get());
        toasts.update(&mut cx, |toasts, cx| {
            toasts.finish_comment_deletion("c1", Ok(()), cx);
        });
        cx.run_until_parked();

        assert!(went_on.get());
    }

    #[test]
    fn the_app_goes_on_without_an_answer_after_a_few_seconds() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        show_archive(&toasts, "a", &mut cx);
        let went_on = go_on(&mut cx);

        cx.executor().advance_clock(LONGEST_WAIT);

        assert!(went_on.get());
    }
}
