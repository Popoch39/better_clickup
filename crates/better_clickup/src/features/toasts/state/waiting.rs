//! Sending at once the archives and deletions still waiting for their Undo toast to close, as the
//! app or the Session ends, and waiting for ClickUp to answer them, for a few seconds at most.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

use gpui_kit::{AppContext as _, Context, Task};
use tokio::sync::oneshot;

use super::{Toast, ToastContent, ToastId, Toasts};

/// The longest the app waits for ClickUp to answer the removals it sends as it ends.
pub(super) const ANSWER_LIMIT: Duration = Duration::from_secs(3);

impl Toasts {
    /// Sends every removal and Comment deletion still waiting for its Undo toast to close, taking
    /// its toast away. The task returned ends once ClickUp has answered every one sent, or once
    /// [`ANSWER_LIMIT`] has passed; none comes back when none waits for an answer.
    pub fn send_waiting(&mut self, cx: &mut Context<Self>) -> Option<Task<()>> {
        let waiting: Vec<ToastId> = self
            .toasts
            .iter()
            .filter(|toast| {
                matches!(
                    toast.content,
                    ToastContent::Removal(_) | ToastContent::CommentDeletion(_)
                )
            })
            .map(Toast::id)
            .collect();
        for id in waiting {
            self.dismiss(id, cx);
        }
        if self.nothing_sent() {
            return None;
        }
        let (answered, all_answered) = oneshot::channel();
        self.answer_waiters.push(answered);
        let limit = cx.background_executor().timer(ANSWER_LIMIT);
        Some(cx.background_spawn(first_of(all_answered, limit)))
    }

    /// Whether every removal and Comment deletion sent was answered.
    fn nothing_sent(&self) -> bool {
        self.sent.is_empty() && self.sent_comments.is_empty()
    }

    /// Tells whoever waits for ClickUp's answers that every removal sent was answered, once none
    /// is left.
    pub(super) fn tell_answered(&mut self) {
        if !self.nothing_sent() {
            return;
        }
        for waiter in self.answer_waiters.drain(..) {
            // A waiter gone, past its limit, no longer needs telling.
            waiter.send(()).ok();
        }
    }
}

/// Ends as soon as `one` or `other` ends.
async fn first_of(mut one: impl Future + Unpin, mut other: impl Future + Unpin) {
    poll_fn(|context| {
        let ended = Pin::new(&mut one).poll(context).is_ready()
            || Pin::new(&mut other).poll(context).is_ready();
        if ended {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}
