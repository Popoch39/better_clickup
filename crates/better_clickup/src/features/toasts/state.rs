//! The toasts of the shell, which outlive the Board of the List they are about: the error notices
//! of the board, in order, each until it is closed or hides by itself, and where the stack floats.

use std::time::Duration;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};

use crate::features::board::Notice;

/// How long a toast stays before it hides by itself.
const TOAST_LIFETIME: Duration = Duration::from_secs(6);
/// How many toasts show at once: the oldest leaves as another one comes.
const MAX_TOASTS: usize = 3;

/// Names one toast for as long as the app runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

impl ToastId {
    /// The number of the toast, which keys what is drawn of it.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// A toast of the stack: an error notice, which hides by itself after a while.
pub struct Toast {
    id: ToastId,
    notice: Notice,
    /// Hides the toast once its time is up; dropped with it.
    _expiry: Task<()>,
}

impl Toast {
    pub fn id(&self) -> ToastId {
        self.id
    }

    /// What the toast tells.
    pub fn notice(&self) -> &Notice {
        &self.notice
    }
}

/// Where the stack floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToastPlacement {
    /// Near the bottom of the window, where no dock is.
    Bottom,
    /// Over the dock of the List shown, slid sideways by `shift` logical pixels with it.
    OverDock { shift: f32 },
}

/// The toasts of the shell. One for the app, from [`Toasts::global`].
pub struct Toasts {
    /// Oldest first.
    toasts: Vec<Toast>,
    next_id: u64,
    /// Whether the main area shows a List, with its dock.
    list_shown: bool,
    /// How far the dock of the List is slid sideways, from its centre.
    dock_shift: f32,
}

struct GlobalToasts(Entity<Toasts>);

impl Global for GlobalToasts {}

impl Toasts {
    /// The toasts of the app, made the first time they are asked for.
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(GlobalToasts(toasts)) = cx.try_global::<GlobalToasts>() {
            return toasts.clone();
        }
        let toasts = cx.new(|_| Self::new());
        cx.set_global(GlobalToasts(toasts.clone()));
        toasts
    }

    fn new() -> Self {
        Self {
            toasts: Vec::new(),
            next_id: 0,
            list_shown: false,
            dock_shift: 0.,
        }
    }

    /// The toasts showing, oldest first.
    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    /// Shows `notice` in front of the stack until it is closed or hides by itself. The oldest
    /// toast leaves when the stack is full.
    pub fn show_error(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let id = ToastId(self.next_id);
        self.next_id += 1;
        let expiry = cx.spawn(async move |toasts, cx| {
            cx.background_executor().timer(TOAST_LIFETIME).await;
            // Toasts already released have nothing left to hide.
            toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx)).ok();
        });
        self.toasts.push(Toast {
            id,
            notice,
            _expiry: expiry,
        });
        if self.toasts.len() > MAX_TOASTS {
            self.toasts.remove(0);
        }
        cx.notify();
    }

    /// Takes the toast `id` away, if it still shows.
    pub fn dismiss(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let count = self.toasts.len();
        self.toasts.retain(|toast| toast.id != id);
        if self.toasts.len() != count {
            cx.notify();
        }
    }

    /// Where the stack floats: over the dock while the main area shows a List.
    pub fn placement(&self) -> ToastPlacement {
        if self.list_shown {
            ToastPlacement::OverDock {
                shift: self.dock_shift,
            }
        } else {
            ToastPlacement::Bottom
        }
    }

    /// Tells whether the main area shows a List, whose dock the stack floats over.
    pub fn set_list_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.list_shown != shown {
            self.list_shown = shown;
            cx.notify();
        }
    }

    /// Tells how far the dock of the List is slid sideways, `shift` logical pixels from its
    /// centre, left when negative.
    pub fn set_dock_shift(&mut self, shift: f32, cx: &mut Context<Self>) {
        if self.dock_shift != shift {
            self.dock_shift = shift;
            cx.notify();
        }
    }
}

/// What `read` makes of the notice of the newest toast of the app, for the tests of what shows
/// one.
#[cfg(test)]
pub(crate) fn newest_notice<R>(cx: &mut App, read: impl FnOnce(Option<&Notice>) -> R) -> R {
    let toasts = Toasts::global(cx);
    read(toasts.read(cx).toasts().last().map(Toast::notice))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use clickup::Error;
    use gpui_kit::TestAppContext;

    use super::*;

    fn toasts(cx: &mut TestAppContext) -> Entity<Toasts> {
        cx.update(Toasts::global)
    }

    fn task_gone(list_name: &str) -> Notice {
        Notice::TaskGone {
            list_name: list_name.to_owned(),
        }
    }

    /// The names of the Lists the toasts showing tell a Task is gone from, oldest first.
    fn gone_from(toasts: &Entity<Toasts>, cx: &TestAppContext) -> Vec<String> {
        toasts.read_with(cx, |toasts, _| {
            toasts
                .toasts()
                .iter()
                .map(|toast| match toast.notice() {
                    Notice::TaskGone { list_name } => list_name.clone(),
                    _ => "other".to_owned(),
                })
                .collect()
        })
    }

    #[test]
    fn an_error_shows_in_the_stack() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 14"]);
    }

    #[test]
    fn an_error_shows_until_its_time_is_up() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        cx.executor()
            .advance_clock(TOAST_LIFETIME - Duration::from_millis(1));

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 14"]);
    }

    #[test]
    fn an_error_hides_by_itself_once_its_time_is_up() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
        });

        cx.executor().advance_clock(TOAST_LIFETIME);

        assert!(gone_from(&toasts, &cx).is_empty());
    }

    #[test]
    fn a_dismissed_error_leaves_the_others() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
            toasts.show_error(task_gone("Sprint 15"), cx);
        });
        let first = toasts.read_with(&cx, |toasts, _| toasts.toasts()[0].id());

        toasts.update(&mut cx, |toasts, cx| toasts.dismiss(first, cx));

        assert_eq!(gone_from(&toasts, &cx), ["Sprint 15"]);
    }

    #[test]
    fn the_stack_keeps_the_three_newest() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            for name in ["1", "2", "3", "4"] {
                toasts.show_error(task_gone(name), cx);
            }
        });

        assert_eq!(gone_from(&toasts, &cx), ["2", "3", "4"]);
    }

    #[test]
    fn the_newest_is_the_last_shown() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.show_error(task_gone("Sprint 14"), cx);
            let error = Error::Unauthorized;
            toasts.show_error(Notice::CommentNotDeleted { error }, cx);
        });

        let newest = toasts.read_with(&cx, |toasts, _| {
            matches!(
                toasts.toasts().last().map(Toast::notice),
                Some(Notice::CommentNotDeleted { .. })
            )
        });
        assert!(newest);
    }

    #[test]
    fn the_stack_floats_near_the_bottom_without_a_list() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| toasts.set_dock_shift(-200., cx));

        let placement = toasts.read_with(&cx, |toasts, _| toasts.placement());
        assert_eq!(placement, ToastPlacement::Bottom);
    }

    #[test]
    fn the_stack_floats_over_the_dock_of_the_list_shown() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);

        toasts.update(&mut cx, |toasts, cx| {
            toasts.set_list_shown(true, cx);
            toasts.set_dock_shift(-200., cx);
        });

        let placement = toasts.read_with(&cx, |toasts, _| toasts.placement());
        assert_eq!(placement, ToastPlacement::OverDock { shift: -200. });
    }

    #[test]
    fn telling_the_same_placement_again_notifies_no_one() {
        let mut cx = TestAppContext::single();
        let toasts = toasts(&mut cx);
        toasts.update(&mut cx, |toasts, cx| toasts.set_list_shown(true, cx));
        let notified = Rc::new(Cell::new(0));
        let counter = notified.clone();
        let _observer =
            cx.update(|cx| cx.observe(&toasts, move |_, _| counter.set(counter.get() + 1)));

        toasts.update(&mut cx, |toasts, cx| {
            toasts.set_list_shown(true, cx);
            toasts.set_dock_shift(0., cx);
        });

        assert_eq!(notified.get(), 0);
    }
}
