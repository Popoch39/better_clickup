//! The stack of toasts of the shell, at the bottom of the main area: over the dock while it shows
//! a List, sliding sideways with the dock as the drawer opens, and near the bottom of the window
//! elsewhere. A toast rises in, fades in and grows to its width, and leaves quicker than it came.
//! The newest toast is in front and the older ones are tucked behind it, narrower and peeking out
//! above it; the pointer over the stack spreads it out and holds the time of every toast. Toasts
//! slide to their new place as one comes or leaves.
//!
//! A view of its own, cached by the shell: its animations draw the stack again, and not the shell
//! under it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::base::{Presence, transition};
use gpui_kit::component::h_flex;
use gpui_kit::{
    AnyElement, Bounds, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, Subscription, Task, WeakEntity, Window, div, px,
};

use super::error_toast::{ErrorToast, ToastText, notice_text};
use super::pill::{ToastFrame, WIDTH};
use super::progress_bar::BarClock;
use super::state::{Countdown, Toast, ToastContent, ToastId, ToastPlacement, Toasts};
use super::undo_toast::{
    UndoText, UndoToast, bulk_change_text, comment_deletion_text, removal_text, status_change_text,
};
use crate::features::board::DOCK_REACH;
use crate::theme::animation_clock::animation_epoch;
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};
use crate::theme::motion::{self, QUICK, SLIDE, SLOW};

/// How far above the bottom of the window the stack floats where no dock is.
const BOTTOM: f32 = 28.;
/// How far above the bottom of the window the stack floats over the dock: the main area keeps the
/// gap of the shell around the Board view, which keeps it again above its dock.
const OVER_DOCK: f32 = SHELL_GAP + DOCK_REACH + SHELL_GAP;
/// The height the stack is laid out in, room enough for three toasts spread over the dock.
const HEIGHT: f32 = 400.;
/// The room between two toasts of the stack spread out.
const GAP: f32 = 8.;
/// How far each toast behind the front one peeks out above the one before it, collapsed.
const PEEK: f32 = 10.;
/// How much narrower each toast behind the front one is drawn, collapsed, as a share of its width.
const BEHIND_SHRINK: f32 = 0.05;
/// The height taken for a toast until it is drawn once: an Undo toast's.
const UNMEASURED_HEIGHT: f32 = 52.;

pub struct ToastStack {
    toasts: Entity<Toasts>,
    /// The toasts drawn, oldest first: those showing, and those leaving until they are out.
    shown: Vec<ShownToast>,
    placement: ToastPlacement,
    /// Whether the stack is spread out, while the pointer is over it.
    spread: bool,
    /// The height of each toast as last drawn, oldest first, to lay the others out from.
    heights: Rc<RefCell<Vec<(ToastId, f32)>>>,
    /// When the shared animation clock started, on which the bars of the toasts run.
    epoch: Instant,
    _toasts_changed: Subscription,
}

/// A toast as the stack draws it.
struct ShownToast {
    id: ToastId,
    text: ShownText,
    countdown: Countdown,
    /// Where the toast lies in the stack; kept as it was while it leaves.
    place: Place,
    /// Drops the toast once it has left; set as it starts to leave.
    leave: Option<Task<()>>,
}

/// Where a toast lies in the stack.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    /// How far its bottom is above the bottom of the stack.
    bottom: f32,
    /// How much of its width it is drawn at.
    scale: f32,
}

impl Place {
    const FRONT: Self = Self {
        bottom: 0.,
        scale: 1.,
    };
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
            ToastContent::CommentDeletion(_) => Self::Undo(comment_deletion_text()),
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
            spread: false,
            heights: Rc::default(),
            epoch: animation_epoch(cx),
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

    /// Takes in the toasts, their time and the placement of the stack as they stand: a toast that
    /// came is drawn, one that went starts to leave, and the others are laid out again. Returns
    /// whether anything changed.
    fn follow_toasts(&mut self, cx: &mut Context<Self>) -> bool {
        let toasts = self.toasts.read(cx);
        let (placement, spread) = (toasts.placement(), toasts.is_paused());
        let mut changed = placement != self.placement || spread != self.spread;
        (self.placement, self.spread) = (placement, spread);
        for toast in toasts.toasts() {
            match self.shown.iter_mut().find(|shown| shown.id == toast.id()) {
                Some(shown) => {
                    changed |= shown.countdown != toast.countdown();
                    shown.countdown = toast.countdown();
                }
                None => {
                    changed = true;
                    self.shown.push(ShownToast {
                        id: toast.id(),
                        text: ShownText::of(toast),
                        countdown: toast.countdown(),
                        place: Place::FRONT,
                        leave: None,
                    });
                }
            }
        }
        let went: Vec<ToastId> = self
            .shown
            .iter()
            .filter(|shown| shown.leave.is_none())
            .map(|shown| shown.id)
            .filter(|id| !toasts.toasts().iter().any(|toast| toast.id() == *id))
            .collect();
        changed |= !went.is_empty();
        for id in went {
            self.start_leaving(id, cx);
        }
        if changed {
            self.lay_out();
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

    /// The height of the toast `id` as last drawn.
    fn height(&self, id: ToastId) -> f32 {
        self.heights
            .borrow()
            .iter()
            .find(|(drawn, _)| *drawn == id)
            .map_or(UNMEASURED_HEIGHT, |(_, height)| *height)
    }

    /// Gives each toast showing its place, newest in front: tucked behind the toast before it,
    /// or under it with a gap once spread. A toast leaving keeps its place.
    fn lay_out(&mut self) {
        let showing: Vec<ToastId> = self
            .shown
            .iter()
            .rev()
            .filter(|shown| shown.leave.is_none())
            .map(|shown| shown.id)
            .collect();
        let heights: Vec<f32> = showing.iter().map(|id| self.height(*id)).collect();
        let places = if self.spread {
            spread_places(&heights)
        } else {
            collapsed_places(&heights)
        };
        for (id, place) in showing.into_iter().zip(places) {
            if let Some(shown) = self.shown.iter_mut().find(|shown| shown.id == id) {
                shown.place = place;
            }
        }
    }

    /// How tall the toasts showing stand from the bottom of the stack, to hold the pointer over.
    fn reach(&self) -> f32 {
        self.shown
            .iter()
            .filter(|shown| shown.leave.is_none())
            .map(|shown| shown.place.bottom + self.height(shown.id))
            .fold(0., f32::max)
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

    /// The toast `shown`, coming in, leaving or sliding to its place; none once it is out.
    fn toast(
        &self,
        shown: &ShownToast,
        clock: BarClock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let leaving = shown.leave.is_some();
        let duration = if leaving { QUICK } else { SLIDE };
        let key = |name: &'static str| ElementId::NamedInteger(name.into(), shown.id.number());
        let presence = Presence::new(key("toast-presence"), !leaving)
            .transition(motion::eased(duration))
            .sample(window, cx);
        if !presence.should_render() {
            return None;
        }
        let eased = motion::eased(SLIDE);
        let bottom = transition(
            key("toast-bottom"),
            shown.place.bottom,
            eased.clone(),
            window,
            cx,
        );
        let scale = transition(key("toast-scale"), shown.place.scale, eased, window, cx);
        let frame = ToastFrame {
            presence: presence.progress,
            scale,
            countdown: shown.countdown,
            clock,
        };
        let pill = match &shown.text {
            ShownText::Error(text) => {
                ErrorToast::new(shown.id, text.clone(), &self.toasts, frame).into_any_element()
            }
            ShownText::Undo(text) => {
                UndoToast::new(shown.id, text.clone(), &self.toasts, frame).into_any_element()
            }
        };
        let slot = h_flex()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(bottom))
            .justify_center()
            .child(pill);
        Some(slot.into_any_element())
    }

    /// Spans the toasts showing, over them: holds the time of every toast and spreads the stack
    /// while the pointer is over it, gaps between toasts included. It takes no pointer from them.
    fn hover_area(&self) -> impl IntoElement {
        let toasts = self.toasts.clone();
        div()
            .id("toast-stack-hover")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(self.reach()))
            .on_hover(move |hovered, _, cx| {
                toasts.update(cx, |toasts, cx| toasts.set_paused(*hovered, cx));
            })
    }
}

/// The places of toasts `heights` tall, newest first, collapsed: each tucked behind the one
/// before it, peeking out above it and narrower.
fn collapsed_places(heights: &[f32]) -> Vec<Place> {
    let front = heights.first().copied().unwrap_or(UNMEASURED_HEIGHT);
    heights
        .iter()
        .enumerate()
        .map(|(depth, height)| Place {
            bottom: (front - height).max(0.) + PEEK * depth as f32,
            scale: 1. - BEHIND_SHRINK * depth as f32,
        })
        .collect()
}

/// The places of toasts `heights` tall, newest first, spread out: each above the one before it,
/// with a gap between them.
fn spread_places(heights: &[f32]) -> Vec<Place> {
    heights
        .iter()
        .scan(0., |bottom, height| {
            let place = Place {
                bottom: *bottom,
                scale: 1.,
            };
            *bottom += height + GAP;
            Some(place)
        })
        .collect()
}

/// Takes in the height of each toast drawn, `drawn` in the order of `bounds`, and has `stack`
/// laid out again on the next frame when one changed.
fn measure(
    heights: &RefCell<Vec<(ToastId, f32)>>,
    drawn: &[ToastId],
    bounds: &[Bounds<Pixels>],
    stack: &WeakEntity<ToastStack>,
    window: &mut Window,
) {
    let measured = drawn
        .iter()
        .zip(bounds)
        .map(|(id, bounds)| (*id, f32::from(bounds.size.height)));
    if heights.borrow().iter().copied().eq(measured.clone()) {
        return;
    }
    *heights.borrow_mut() = measured.collect();
    let stack = stack.clone();
    window.on_next_frame(move |_, cx| {
        // A stack already released has nothing to lay out.
        stack
            .update(cx, |stack, cx| {
                stack.lay_out();
                cx.notify();
            })
            .ok();
    });
}

impl Render for ToastStack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bottom, shift) = self.place(window, cx);
        let clock = BarClock {
            now: cx.background_executor().now(),
            epoch: self.epoch,
        };
        let mut drawn = Vec::with_capacity(self.shown.len());
        let mut toasts: Vec<AnyElement> = Vec::with_capacity(self.shown.len());
        for shown in &self.shown {
            if let Some(toast) = self.toast(shown, clock, window, cx) {
                drawn.push(shown.id);
                toasts.push(toast);
            }
        }
        let (heights, stack) = (Rc::clone(&self.heights), cx.entity().downgrade());
        let column = div()
            .relative()
            .w(px(WIDTH))
            .h(px(self.reach()))
            .on_children_prepainted(move |bounds, window, _| {
                measure(&heights, &drawn, &bounds, &stack, window);
            })
            .children(toasts)
            .child(self.hover_area());
        // Spans the main area to centre the toasts; only the toasts take the pointer.
        h_flex()
            .relative()
            .left(px(shift))
            .size_full()
            .justify_center()
            .items_end()
            .pb(px(bottom))
            .child(column)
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
    use crate::features::toasts::undo_toast::{undo_button_selector, undo_toast_selector};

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

    /// Shows the Undo toast of the archive of a Task, and returns it.
    fn show_archive(toasts: &Entity<Toasts>, cx: &mut VisualTestContext) -> ToastId {
        let client = Client::with_personal_api_token("pk_test", Some("http://127.0.0.1:9"))
            .expect("the client builds");
        let removal = TaskRemoval::new(
            Removal::Archive,
            "900",
            vec![task("a", "to do", 1.)],
            Arc::new(client),
        );
        toasts.update(cx, |toasts, cx| {
            toasts.show_removal(removal, cx);
            toasts
                .toasts()
                .last()
                .map(Toast::id)
                .expect("the toast shows")
        })
    }

    /// Shows three Undo toasts, and returns them oldest first once they have settled.
    fn show_three(toasts: &Entity<Toasts>, cx: &mut VisualTestContext) -> [ToastId; 3] {
        let ids = [(); 3].map(|()| show_archive(toasts, cx));
        advance(FRAMES_TO_SETTLE, cx);
        ids
    }

    /// Where the element named `selector` lies, while it is drawn. gpui looks selectors up for
    /// as long as the window lives.
    fn drawn_bounds(selector: String, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.debug_bounds(Box::leak(selector.into_boxed_str()))
    }

    /// Where the Undo toast `id` lies, while it is drawn.
    fn undo_bounds(id: ToastId, cx: &mut VisualTestContext) -> Bounds<Pixels> {
        drawn_bounds(undo_toast_selector(id), cx).expect("the Undo toast is drawn")
    }

    /// Puts the pointer over the Undo toast `id`, and lets the stack settle.
    fn hover(id: ToastId, cx: &mut VisualTestContext) {
        let over = undo_bounds(id, cx).center();
        cx.simulate_mouse_move(over, None, Modifiers::none());
        advance(FRAMES_TO_SETTLE, cx);
    }

    #[test]
    fn an_archive_draws_its_undo_toast() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);

        let id = show_archive(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);

        assert!(drawn_bounds(undo_toast_selector(id), cx).is_some());
    }

    #[test]
    fn the_undo_button_takes_the_undo_toast_away() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let id = show_archive(&toasts, cx);
        advance(FRAMES_TO_SETTLE, cx);
        let undo = drawn_bounds(undo_button_selector(id), cx).expect("the Undo button is drawn");

        cx.simulate_click(undo.center(), Modifiers::none());
        advance(FRAMES_TO_SETTLE, cx);

        assert!(toasts.read_with(cx, |toasts, _| toasts.toasts().is_empty()));
        assert!(drawn_bounds(undo_toast_selector(id), cx).is_none());
    }

    #[test]
    fn older_toasts_tuck_behind_the_newest_peeking_out_above_it() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);

        let [oldest, _, newest] = show_three(&toasts, cx);

        let (oldest, newest) = (undo_bounds(oldest, cx), undo_bounds(newest, cx));
        assert!(oldest.top() < newest.top());
        assert!(oldest.bottom() > newest.top());
        assert!(oldest.size.width < newest.size.width);
    }

    #[test]
    fn the_pointer_over_the_stack_spreads_it_out() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let [oldest, middle, newest] = show_three(&toasts, cx);

        hover(newest, cx);

        let [oldest, middle, newest] = [oldest, middle, newest].map(|id| undo_bounds(id, cx));
        assert!(oldest.bottom() < middle.top());
        assert!(middle.bottom() < newest.top());
        assert_eq!(oldest.size.width, newest.size.width);
    }

    #[test]
    fn the_pointer_over_the_stack_holds_the_time_of_its_toasts() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let [_, _, newest] = show_three(&toasts, cx);

        hover(newest, cx);

        assert!(toasts.read_with(cx, |toasts, _| toasts.is_paused()));
    }

    #[test]
    fn the_pointer_leaving_the_stack_lets_time_run_again() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let [_, _, newest] = show_three(&toasts, cx);
        hover(newest, cx);

        cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::none());
        advance(FRAMES_TO_SETTLE, cx);

        assert!(!toasts.read_with(cx, |toasts, _| toasts.is_paused()));
    }

    #[test]
    fn the_undo_of_an_older_toast_is_reachable_once_spread() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let [oldest, middle, newest] = show_three(&toasts, cx);
        hover(newest, cx);
        let undo =
            drawn_bounds(undo_button_selector(oldest), cx).expect("the Undo button is drawn");

        cx.simulate_click(undo.center(), Modifiers::none());

        let left: Vec<ToastId> = toasts.read_with(cx, |toasts, _| {
            toasts.toasts().iter().map(Toast::id).collect()
        });
        assert_eq!(left, [middle, newest]);
    }

    #[test]
    fn toasts_slide_to_their_new_place_as_one_leaves() {
        let mut cx = TestAppContext::single();
        let (toasts, cx) = stack_window(&mut cx);
        let [oldest, middle, newest] = show_three(&toasts, cx);
        hover(newest, cx);
        let before = undo_bounds(oldest, cx).bottom();

        toasts.update(cx, |toasts, cx| toasts.undo(middle, cx));
        advance(2, cx);
        let sliding = undo_bounds(oldest, cx).bottom();
        advance(FRAMES_TO_SETTLE, cx);
        let after = undo_bounds(oldest, cx).bottom();

        assert!(after > before);
        assert!(before < sliding && sliding < after);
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
