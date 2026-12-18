//! The stack of toasts of the shell, at the bottom of the main area: over the dock while it shows
//! a List, sliding sideways with the dock as the drawer opens, and near the bottom of the window
//! elsewhere. A toast rises in, fades in and grows to its width, and leaves quicker than it came.
//! A view of its own, cached by the shell: its animations draw the stack again, and not the shell
//! under it.

use gpui_kit::base::{Presence, transition};
use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, Context, ElementId, Entity, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, Subscription, Task, Window, px,
};

use super::error_toast::{ErrorToast, ToastText, notice_text};
use super::state::{Toast, ToastContent, ToastId, ToastPlacement, Toasts};
use super::undo_toast::{UndoText, UndoToast, bulk_change_text, removal_text, status_change_text};
use crate::features::board::DOCK_REACH;
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};
use crate::theme::motion::{self, QUICK, SLIDE, SLOW};

/// How far above the bottom of the window the stack floats where no dock is.
const BOTTOM: f32 = 28.;
/// How far above the bottom of the window the stack floats over the dock: the main area keeps the
/// gap of the shell around the Board view, which keeps it again above its dock.
const OVER_DOCK: f32 = SHELL_GAP + DOCK_REACH + SHELL_GAP;
/// The height the stack is laid out in, room enough for three toasts over the dock.
const HEIGHT: f32 = 400.;
/// The room between two toasts.
const GAP: f32 = 8.;

pub struct ToastStack {
    toasts: Entity<Toasts>,
    /// The toasts drawn, oldest first: those showing, and those leaving until they are out.
    shown: Vec<ShownToast>,
    placement: ToastPlacement,
    _toasts_changed: Subscription,
}

/// A toast as the stack draws it.
struct ShownToast {
    id: ToastId,
    text: ShownText,
    /// Drops the toast once it has left; set as it starts to leave.
    leave: Option<Task<()>>,
}

/// What a toast drawn says, kept while it leaves.
enum ShownText {
    Error(ToastText),
    Undo(UndoText),
}

impl ShownText {
    fn of(toast: &Toast) -> Self {
        match toast.content() {
            ToastContent::Error(notice) => Self::Error(notice_text(notice)),
            ToastContent::Removal(removal) => Self::Undo(removal_text(removal)),
            ToastContent::StatusChange(change) => Self::Undo(status_change_text(change)),
            ToastContent::BulkChange(change) => Self::Undo(bulk_change_text(change)),
        }
    }
}

impl ToastStack {
    pub fn new(toasts: Entity<Toasts>, cx: &mut Context<Self>) -> Self {
        let toasts_changed = cx.observe(&toasts, |stack, _, cx| {
            if stack.follow_toasts(cx) {
                cx.notify();
            }
        });
        let placement = toasts.read(cx).placement();
        let mut stack = Self {
            toasts,
            shown: Vec::new(),
            placement,
            _toasts_changed: toasts_changed,
        };
        stack.follow_toasts(cx);
        stack
    }

    /// Where the stack lies: across the main area, right of the navigation, up from the bottom of
    /// the window. A cached view is laid out from this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .left(px(RAIL_WIDTH + SIDEBAR_WIDTH))
            .right_0()
            .bottom_0()
            .h(px(HEIGHT))
    }

    /// Takes in the toasts and the placement of the stack as they stand: a toast that came is
    /// drawn, one that went starts to leave. Returns whether anything changed.
    fn follow_toasts(&mut self, cx: &mut Context<Self>) -> bool {
        let toasts = self.toasts.read(cx);
        let placement = toasts.placement();
        let came: Vec<ShownToast> = toasts
            .toasts()
            .iter()
            .filter(|toast| !self.shown.iter().any(|shown| shown.id == toast.id()))
            .map(|toast| ShownToast {
                id: toast.id(),
                text: ShownText::of(toast),
                leave: None,
            })
            .collect();
        let went: Vec<ToastId> = self
            .shown
            .iter()
            .filter(|shown| shown.leave.is_none())
            .map(|shown| shown.id)
            .filter(|id| !toasts.toasts().iter().any(|toast| toast.id() == *id))
            .collect();
        let changed = !came.is_empty() || !went.is_empty() || placement != self.placement;
        self.placement = placement;
        self.shown.extend(came);
        for id in went {
            self.start_leaving(id, cx);
        }
        changed
    }

    /// Lets the toast `id` leave, then drops it once it is out.
    fn start_leaving(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let leave = cx.spawn(async move |stack, cx| {
            cx.background_executor().timer(QUICK).await;
            // A stack already released has nothing left to drop.
            stack
                .update(cx, |stack, cx| {
                    stack.shown.retain(|shown| shown.id != id);
                    cx.notify();
                })
                .ok();
        });
        if let Some(shown) = self.shown.iter_mut().find(|shown| shown.id == id) {
            shown.leave = Some(leave);
        }
    }

    /// How far above the bottom of the window the stack floats, and how far it is slid sideways,
    /// eased as the dock is.
    fn place(&self, window: &mut Window, cx: &mut Context<Self>) -> (f32, f32) {
        let (bottom, shift) = match self.placement {
            ToastPlacement::Bottom => (BOTTOM, 0.),
            ToastPlacement::OverDock { shift } => (OVER_DOCK, shift),
        };
        let bottom = transition(
            "toast-stack-bottom",
            bottom,
            motion::eased(SLOW),
            window,
            cx,
        );
        let shift = transition("toast-stack-shift", shift, motion::eased(SLOW), window, cx);
        (bottom, shift)
    }

    /// The toast `shown`, coming in or leaving; none once it is out.
    fn toast(
        &self,
        shown: &ShownToast,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let leaving = shown.leave.is_some();
        let duration = if leaving { QUICK } else { SLIDE };
        let key = ElementId::NamedInteger("toast-presence".into(), shown.id.number());
        let presence = Presence::new(key, !leaving)
            .transition(motion::eased(duration))
            .sample(window, cx);
        presence.should_render().then(|| match &shown.text {
            ShownText::Error(text) => {
                ErrorToast::new(shown.id, text.clone(), &self.toasts, presence.progress)
                    .into_any_element()
            }
            ShownText::Undo(text) => {
                UndoToast::new(shown.id, text.clone(), &self.toasts, presence.progress)
                    .into_any_element()
            }
        })
    }
}

impl Render for ToastStack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bottom, shift) = self.place(window, cx);
        let toasts: Vec<AnyElement> = self
            .shown
            .iter()
            .filter_map(|shown| self.toast(shown, window, cx))
            .collect();
        // Spans the main area to centre the toasts; only the toasts take the pointer.
        v_flex()
            .relative()
            .left(px(shift))
            .size_full()
            .justify_end()
            .items_center()
            .gap(px(GAP))
            .pb(px(bottom))
            .children(toasts)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui_kit::{
        AppContext as _, Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, div, point,
        size,
    };

    use super::*;
    use crate::features::board::Notice;
    use std::sync::Arc;

    use clickup::Client;

    use crate::features::board::Removal;
    use crate::features::board::fixtures::task;
    use crate::features::toasts::error_toast::TOAST_SELECTOR;
    use crate::features::toasts::pill::WIDTH;
    use crate::features::toasts::state::TaskRemoval;
    use crate::features::toasts::undo_toast::{UNDO_BUTTON_SELECTOR, UNDO_TOAST_SELECTOR};

    const FRAME: Duration = Duration::from_millis(16);
    const FRAMES_TO_SETTLE: usize = 30;
    const WINDOW_WIDTH: f32 = 1200.;
    const WINDOW_HEIGHT: f32 = 800.;

    /// A window of a usual size that draws the stack where the shell does, and the toasts it
    /// draws.
    fn stack_window(cx: &mut TestAppContext) -> (Entity<Toasts>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let toasts = cx.update(Toasts::global);
        let stack = cx.new(|cx| ToastStack::new(toasts.clone(), cx));
        let (_, cx) = cx.add_window_view(|_, _| Shell { stack });
        cx.simulate_resize(size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)));
        (toasts, cx)
    }

    /// Lays the stack out as the shell does.
    struct Shell {
        stack: Entity<ToastStack>,
    }

    impl Render for Shell {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .size_full()
                .child(self.stack.clone().cached(ToastStack::layout()))
        }
    }

    fn advance(frames: usize, cx: &mut VisualTestContext) {
        for _ in 0..frames {
            cx.executor().advance_clock(FRAME);
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
    }

    /// Shows a notice that a Task is gone, and returns its toast.
    fn show_error(toasts: &Entity<Toasts>, cx: &mut VisualTestContext) -> ToastId {
        toasts.update(cx, |toasts, cx| {
            let list_name = "Sprint 14".to_owned();
            toasts.show_error(Notice::TaskGone { list_name }, cx);
            toasts
                .toasts()
                .last()
                .map(Toast::id)
                .expect("the toast shows")
        })
    }

    /// Where the error toast lies, while one is drawn.
    fn toast_bounds(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.debug_bounds(TOAST_SELECTOR)
    }

    /// The middle of the main area, right of the navigation.
    fn main_area_centre() -> f32 {
        (RAIL_WIDTH + SIDEBAR_WIDTH + WINDOW_WIDTH) / 2.
    }

    /// Shows the Undo toast of the archive of a Task.
    fn show_archive(toasts: &Entity<Toasts>, cx: &mut VisualTestContext) {
        let client = Client::with_personal_api_token("pk_test", Some("http://127.0.0.1:9"))
            .expect("the client builds");
        let removal = TaskRemoval::new(
            Removal::Archive,
            "900",
            vec![task("a", "to do", 1.)],
            Arc::new(client),
        );
        toasts.update(cx, |toasts, cx| toasts.show_removal(removal, cx));
    }

    #[test]
    fn an_archive_draws_its_undo_toast() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);

        show_archive(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        assert!(cx.debug_bounds(UNDO_TOAST_SELECTOR).is_some());
    }

    #[test]
    fn the_undo_button_takes_the_undo_toast_away() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        show_archive(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);
        let undo = cx
            .debug_bounds(UNDO_BUTTON_SELECTOR)
            .expect("the Undo button is drawn");

        cx.simulate_click(undo.center(), Modifiers::none());
        advance(FRAMES_TO_SETTLE, cx);

        assert!(toasts.read_with(cx, |toasts, _| toasts.toasts().is_empty()));
        assert!(cx.debug_bounds(UNDO_TOAST_SELECTOR).is_none());
    }

    #[test]
    fn an_error_shown_draws_its_toast() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);

        show_error(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        assert!(toast_bounds(cx).is_some());
    }

    #[test]
    fn a_toast_comes_in_narrower_than_its_place() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);

        show_error(&toasts, cx);
        advance(1, cx);
        let coming = toast_bounds(cx).expect("the toast is drawn as it comes");
        advance(FRAMES_TO_SETTLE, cx);
        let settled = toast_bounds(cx).expect("the toast is drawn");

        assert!(coming.size.width < settled.size.width);
        assert_eq!(settled.size.width, px(WIDTH));
    }

    #[test]
    fn the_close_button_takes_the_toast_away() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        show_error(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);
        let toast = toast_bounds(cx).expect("the toast is drawn");

        let close = point(toast.right() - px(24.), toast.center().y);
        cx.simulate_click(close, Modifiers::none());
        advance(FRAMES_TO_SETTLE, cx);

        assert!(toasts.read_with(cx, |toasts, _| toasts.toasts().is_empty()));
        assert!(toast_bounds(cx).is_none());
    }

    #[test]
    fn a_toast_closed_is_drawn_while_it_leaves() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let id = show_error(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        toasts.update(cx, |toasts, cx| toasts.dismiss(id, cx));
        advance(1, cx);

        assert!(toast_bounds(cx).is_some());
    }

    #[test]
    fn the_stack_floats_near_the_bottom_of_the_window_without_a_list() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);

        show_error(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        let toast = toast_bounds(cx).expect("the toast is drawn");
        assert_eq!(toast.bottom(), px(WINDOW_HEIGHT - BOTTOM));
        assert_eq!(toast.center().x, px(main_area_centre()));
    }

    #[test]
    fn the_stack_floats_over_the_dock_of_a_list() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        toasts.update(cx, |toasts, cx| toasts.set_list_shown(true, cx));

        show_error(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        let toast = toast_bounds(cx).expect("the toast is drawn");
        assert_eq!(toast.bottom(), px(WINDOW_HEIGHT - OVER_DOCK));
    }

    #[test]
    fn the_stack_slides_sideways_with_the_dock() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        toasts.update(cx, |toasts, cx| toasts.set_list_shown(true, cx));
        show_error(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        toasts.update(cx, |toasts, cx| toasts.set_dock_shift(-200., cx));
        advance(FRAMES_TO_SETTLE, cx);

        let toast = toast_bounds(cx).expect("the toast is drawn");
        assert_eq!(toast.center().x, px(main_area_centre() - 200.));
    }
}
