//! The thin bar at the bottom of a toast, which empties as the toast's time runs out and holds
//! while the stack is paused. The bar is an SVG the window slides from frame to frame in the scene
//! it already has: the stack is not drawn again as the bar empties. It is drawn again only when
//! the countdown holds or runs again, and starts from the time left then.

use std::time::{Duration, Instant};

use gpui_kit::{
    App, Hsla, IntoElement, ParentElement as _, RenderOnce, Styled as _, TimedTransformation,
    Transformation, Window, div, point, px, rgb, svg,
};

use super::state::Countdown;
use crate::app::PROGRESS_BAR;
use crate::theme::palette::colors;

/// How far in from each end of the pill the track of the bar runs, clear of its rounded ends.
pub(super) const INSET: f32 = 18.;
/// How far above the bottom of the pill the bar runs.
const BOTTOM: f32 = 4.;
/// How thick the bar is.
const THICKNESS: f32 = 2.;
/// How much of the ink of the text the empty track takes.
const TRACK_OPACITY: f32 = 0.12;

/// Where the bar is in time: now, and when the shared animation clock started, on which the
/// window poses the bar.
#[derive(Clone, Copy)]
pub(super) struct BarClock {
    pub(super) now: Instant,
    pub(super) epoch: Instant,
}

/// The bar of a toast whose time is `countdown`, in a track `width` logical pixels wide.
#[derive(IntoElement)]
pub(super) struct ProgressBar {
    countdown: Countdown,
    width: f32,
    clock: BarClock,
}

impl ProgressBar {
    pub(super) fn new(countdown: Countdown, width: f32, clock: BarClock) -> Self {
        Self {
            countdown,
            width,
            clock,
        }
    }

    /// How the window slides the bar: along the time left while the countdown runs, held where it
    /// is otherwise, and under reduced motion.
    fn motion(&self, cx: &App) -> TimedTransformation {
        let left = self.countdown.left_at(self.clock.now);
        if !self.countdown.is_running() || cx.reduce_motion() {
            return slid(offset(left, self.width)).into();
        }
        let elapsed = self.clock.now.saturating_duration_since(self.clock.epoch);
        let motion = BarMotion::of(elapsed, left, self.width);
        TimedTransformation::new(motion.period)
            .from(slid(motion.from))
            .to(slid(motion.to))
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = Hsla::from(rgb(colors().on_ink_panel));
        let bar = svg()
            .path(PROGRESS_BAR)
            .size_full()
            .text_color(rgb(colors().on_ink_muted))
            .with_timed_transformation(self.motion(cx));
        div()
            .absolute()
            .left(px(INSET))
            .right(px(INSET))
            .bottom(px(BOTTOM))
            .h(px(THICKNESS))
            .overflow_hidden()
            .rounded_full()
            .bg(ink.opacity(TRACK_OPACITY))
            .child(bar)
    }
}

/// The bar slid `x` logical pixels sideways, left when negative.
fn slid(x: f32) -> Transformation {
    Transformation::translate(point(px(x), px(0.)))
}

/// How far left the bar is slid with `left` of the toast's time to go, in a track `width` wide:
/// not at all with the whole of it, the whole width with none.
fn offset(left: Duration, width: f32) -> f32 {
    let share_left = left.as_secs_f32() / Countdown::LIFETIME.as_secs_f32();
    -width * (1. - share_left.min(1.))
}

/// The bar sliding at a steady pace on the shared animation clock: from `from` to `to` over
/// each `period`, posed at the time since the clock started modulo `period`.
#[derive(Debug, PartialEq)]
struct BarMotion {
    period: Duration,
    from: f32,
    to: f32,
}

impl BarMotion {
    /// The motion of a bar `elapsed` after the clock started, with `left` of its time to go, in
    /// a track `width` wide: where the time left puts it now, then empty once that time has
    /// passed, before its period starts over.
    fn of(elapsed: Duration, left: Duration, width: f32) -> Self {
        let (period, phase) = period_around(elapsed);
        let pace = width / Countdown::LIFETIME.as_secs_f32();
        let from = offset(left, width) + pace * phase.as_secs_f32();
        let to = from - pace * period.as_secs_f32();
        Self { period, from, to }
    }
}

/// A period at least twice a toast's lifetime, and how far into it `elapsed` is: as near its
/// start as can be, so that the bar empties before the period starts over. The period is short
/// enough for the window to pose the bar precisely however long the app has run.
fn period_around(elapsed: Duration) -> (Duration, Duration) {
    let span = Countdown::LIFETIME * 2;
    if elapsed < span {
        return (elapsed + span, elapsed);
    }
    let (elapsed, span) = (elapsed.as_nanos(), span.as_nanos());
    let periods = elapsed / span;
    let period = elapsed / periods;
    let phase = elapsed - period * periods;
    (nanos(period), nanos(phase))
}

/// `count` nanoseconds, below a few years.
fn nanos(count: u128) -> Duration {
    Duration::from_nanos(u64::try_from(count).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{AppContext as _, Context, Entity, Render, StyleRefinement, TestAppContext};

    use super::*;

    const WIDTH: f32 = 300.;

    /// Where the window poses the bar of `motion` `elapsed` after the clock started: gpui's
    /// linear timed transformation.
    fn pose(motion: &BarMotion, elapsed: Duration) -> f32 {
        let phase = elapsed.as_nanos() % motion.period.as_nanos();
        let share = phase as f64 / motion.period.as_nanos() as f64;
        motion.from + (motion.to - motion.from) * share as f32
    }

    fn assert_near(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.01,
            "{actual} is not near {expected}"
        );
    }

    /// An hour and a bit into the app.
    fn late() -> Duration {
        Duration::from_secs(3600) + Duration::from_millis(123)
    }

    #[test]
    fn a_bar_with_half_its_time_left_is_half_empty() {
        let motion = BarMotion::of(late(), Duration::from_secs(3), WIDTH);

        assert_near(pose(&motion, late()), -150.);
    }

    #[test]
    fn a_bar_is_empty_once_its_time_left_has_passed() {
        let left = Duration::from_secs(3);
        let motion = BarMotion::of(late(), left, WIDTH);

        assert_near(pose(&motion, late() + left), -300.);
    }

    #[test]
    fn a_bar_empties_without_its_period_starting_over() {
        let left = Duration::from_millis(5900);
        let motion = BarMotion::of(late(), left, WIDTH);

        let halfway = pose(&motion, late() + left / 2);
        assert_near(halfway, offset(left / 2, WIDTH));
    }

    #[test]
    fn a_bar_shown_as_the_app_starts_empties_too() {
        let elapsed = Duration::from_secs(2);
        let left = Countdown::LIFETIME;
        let motion = BarMotion::of(elapsed, left, WIDTH);

        assert_near(pose(&motion, elapsed), 0.);
        assert_near(pose(&motion, elapsed + left), -300.);
    }

    /// A view showing a bar that runs, which counts how many times it is drawn.
    struct Running {
        bar: Countdown,
        epoch: Instant,
        drawn: Rc<Cell<usize>>,
    }

    impl Render for Running {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.drawn.set(self.drawn.get() + 1);
            let now = cx.background_executor().now();
            let clock = BarClock {
                now,
                epoch: self.epoch,
            };
            div()
                .relative()
                .size_full()
                .child(ProgressBar::new(self.bar, 284., clock))
        }
    }

    /// Lays the view out apart, as the stack of toasts is.
    struct Holder {
        running: Entity<Running>,
    }

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let size = StyleRefinement::default().w(px(320.)).h(px(52.));
            div().child(self.running.clone().cached(size))
        }
    }

    #[test]
    fn a_bar_empties_without_drawing_its_view_again() {
        let mut cx = TestAppContext::single();
        let epoch = cx.executor().now();
        let bar = Countdown::running_from(epoch);
        let drawn = Rc::new(Cell::new(0));
        let counted = Rc::clone(&drawn);
        let (_, cx) = cx.add_window_view(move |_, cx| Holder {
            running: cx.new(|_| Running {
                bar,
                epoch,
                drawn: counted,
            }),
        });
        cx.run_until_parked();
        let before = drawn.get();

        for _ in 0..10 {
            cx.executor().advance_clock(Duration::from_millis(500));
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
        }

        assert_eq!(drawn.get(), before);
    }
}
