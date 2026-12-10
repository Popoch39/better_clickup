//! How long ago something happened, in the few words the Spatial design uses: "just now",
//! "5m ago", "2h ago", "3d ago".

use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// `elapsed` in the largest whole unit it holds, rounded down, or "just now" under a minute.
pub fn relative_time(elapsed: Duration) -> String {
    match elapsed.as_secs() {
        seconds if seconds < MINUTE => "just now".to_owned(),
        seconds if seconds < HOUR => format!("{}m ago", seconds / MINUTE),
        seconds if seconds < DAY => format!("{}h ago", seconds / HOUR),
        seconds => format!("{}d ago", seconds / DAY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ago(seconds: u64) -> String {
        relative_time(Duration::from_secs(seconds))
    }

    #[test]
    fn says_just_now_under_a_minute() {
        assert_eq!(ago(0), "just now");
        assert_eq!(ago(59), "just now");
    }

    #[test]
    fn counts_whole_minutes_under_an_hour() {
        assert_eq!(ago(MINUTE), "1m ago");
        assert_eq!(ago(35 * MINUTE + 59), "35m ago");
        assert_eq!(ago(HOUR - 1), "59m ago");
    }

    #[test]
    fn counts_whole_hours_under_a_day() {
        assert_eq!(ago(HOUR), "1h ago");
        assert_eq!(ago(DAY - 1), "23h ago");
    }

    #[test]
    fn counts_whole_days_beyond() {
        assert_eq!(ago(DAY), "1d ago");
        assert_eq!(ago(40 * DAY + 5 * HOUR), "40d ago");
    }
}
