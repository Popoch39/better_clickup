//! How many rows of the List view and cards of the columns the tests see drawn, frame after
//! frame: a frame draws the items on screen, however many Tasks the List holds.

use std::cell::Cell;
use std::time::Duration;

use gpui_kit::VisualTestContext;

/// How long a frame lasts on a screen at 60 Hz.
const FRAME: Duration = Duration::from_millis(16);

thread_local! {
    /// The rows and cards drawn since the count was last taken, on the thread of one test.
    static DRAWN: Cell<usize> = const { Cell::new(0) };
    /// The headers of the List view drawn since that count was last taken.
    static HEADERS_DRAWN: Cell<usize> = const { Cell::new(0) };
}

/// Counts one header of the List view drawn.
pub fn count_header_draw() {
    HEADERS_DRAWN.with(|drawn| drawn.set(drawn.get() + 1));
}

/// How many headers of the List view were drawn since that count was last taken, which starts it
/// again.
pub fn take_header_draws() -> usize {
    HEADERS_DRAWN.with(|drawn| drawn.replace(0))
}

/// Counts one row or card drawn.
pub fn count_draw() {
    DRAWN.with(|drawn| drawn.set(drawn.get() + 1));
}

/// How many rows and cards were drawn since the count was last taken, which starts it again.
pub fn take_draws() -> usize {
    DRAWN.with(|drawn| drawn.replace(0))
}

/// Draws the next `frames` frames, and returns the most rows and cards drawn in one, counting
/// as the first those drawn since the count was last taken.
pub fn most_drawn_a_frame(frames: usize, cx: &mut VisualTestContext) -> usize {
    let first = take_draws();
    let others = (0..frames).map(|_| {
        cx.executor().advance_clock(FRAME);
        cx.run_until_parked();
        // Tests have no frame loop: deliver the next frame, as the platform would.
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.refresh();
        });
        take_draws()
    });
    others.fold(first, usize::max)
}
