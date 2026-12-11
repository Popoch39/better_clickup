//! How long to wait before opening the stream of Change notices again.

use std::time::Duration;

/// The wait after the first failure; it doubles after each other one.
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// The longest wait, so that the board follows the stream again soon after the Gateway is back.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// How long a stream stays open before its drop counts as a first failure again.
const STABLE_AFTER: Duration = Duration::from_secs(60);
/// The most doublings of the first wait that stay under the longest one.
const MOST_DOUBLINGS: u32 = 6;

#[derive(Default)]
pub(super) struct Backoff {
    /// How many times in a row the stream failed to open or dropped soon after.
    failures: u32,
}

impl Backoff {
    /// The wait after the stream failed to open.
    pub(super) fn failed(&mut self) -> Duration {
        let doublings = self.failures.min(MOST_DOUBLINGS);
        self.failures = self.failures.saturating_add(1);
        (FIRST_WAIT * 2_u32.pow(doublings)).min(LONGEST_WAIT)
    }

    /// The wait after the stream dropped, having been open for `open_for`.
    pub(super) fn dropped(&mut self, open_for: Duration) -> Duration {
        if open_for >= STABLE_AFTER {
            self.failures = 0;
        }
        self.failed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waits(backoff: &mut Backoff, count: usize) -> Vec<u64> {
        (0..count).map(|_| backoff.failed().as_secs()).collect()
    }

    #[test]
    fn waits_a_second_after_the_first_failure() {
        assert_eq!(Backoff::default().failed(), Duration::from_secs(1));
    }

    #[test]
    fn doubles_the_wait_after_each_failure_up_to_a_minute() {
        let mut backoff = Backoff::default();

        assert_eq!(waits(&mut backoff, 8), [1, 2, 4, 8, 16, 32, 60, 60]);
    }

    #[test]
    fn keeps_growing_the_wait_for_a_stream_that_drops_soon_after_it_opened() {
        let mut backoff = Backoff::default();
        backoff.failed();

        assert_eq!(
            backoff.dropped(Duration::from_secs(5)),
            Duration::from_secs(2)
        );
    }

    #[test]
    fn waits_a_second_again_once_a_stream_stayed_open_a_minute() {
        let mut backoff = Backoff::default();
        waits(&mut backoff, 5);

        assert_eq!(
            backoff.dropped(Duration::from_secs(60)),
            Duration::from_secs(1)
        );
    }

    #[test]
    fn never_overflows_after_many_failures() {
        let mut backoff = Backoff::default();
        waits(&mut backoff, 100);

        assert_eq!(backoff.failed(), Duration::from_secs(60));
    }
}
