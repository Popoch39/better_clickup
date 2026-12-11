//! How many frames a second the window draws, measured from the moments it drew one.

use std::time::{Duration, Instant};

/// The longest wait between two frames of one run of drawing. The window draws on demand: a
/// longer wait is the interface at rest, not a slow frame, and stays out of the rate.
const REST: Duration = Duration::from_millis(250);

/// The frames drawn since the rate was last taken.
#[derive(Default)]
pub struct FrameRate {
    last_frame: Option<Instant>,
    /// The waits between two frames drawn in a row, and how long they add up to.
    intervals: u32,
    drawing: Duration,
}

impl FrameRate {
    /// Counts a frame drawn at `now`.
    pub fn frame_drawn(&mut self, now: Instant) {
        let Some(last_frame) = self.last_frame.replace(now) else {
            return;
        };
        let interval = now.saturating_duration_since(last_frame);
        if interval < REST {
            self.intervals += 1;
            self.drawing += interval;
        }
    }

    /// The frames a second drawn since the last call, while the window was drawing: `None`
    /// when it stayed at rest. Starts the next measure.
    pub fn take(&mut self) -> Option<u32> {
        let (intervals, drawing) = (self.intervals, self.drawing);
        self.intervals = 0;
        self.drawing = Duration::ZERO;
        (!drawing.is_zero()).then(|| (f64::from(intervals) / drawing.as_secs_f64()).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn_every(interval: Duration, frames: u32) -> FrameRate {
        let start = Instant::now();
        let mut rate = FrameRate::default();
        for frame in 0..frames {
            rate.frame_drawn(start + interval * frame);
        }
        rate
    }

    #[test]
    fn measures_the_rate_of_frames_drawn_in_a_row() {
        let mut rate = drawn_every(Duration::from_millis(10), 30);

        assert_eq!(rate.take(), Some(100));
    }

    #[test]
    fn has_no_rate_while_the_window_is_at_rest() {
        let mut rate = drawn_every(Duration::from_secs(1), 5);

        assert_eq!(rate.take(), None);
    }

    #[test]
    fn leaves_the_rest_between_two_runs_out_of_the_rate() {
        let start = Instant::now();
        let mut rate = FrameRate::default();
        for run in [Duration::ZERO, Duration::from_secs(2)] {
            for frame in 0..10 {
                rate.frame_drawn(start + run + Duration::from_millis(20) * frame);
            }
        }

        assert_eq!(rate.take(), Some(50));
    }

    #[test]
    fn starts_a_new_measure_once_taken() {
        let mut rate = drawn_every(Duration::from_millis(10), 30);
        rate.take();

        assert_eq!(rate.take(), None);
    }
}
