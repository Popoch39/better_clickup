//! A time of day as the activity of a Task writes it.

use jiff::civil::Time;

/// `time` on the twelve-hour clock, as ClickUp writes the time of each thing in the activity:
/// "10:16 AM", "2:27 PM".
pub fn clock_label(time: Time) -> String {
    time.strftime("%-I:%M %p").to_string()
}

#[cfg(test)]
mod tests {
    use jiff::civil::time;

    use super::*;

    #[test]
    fn writes_a_morning_time_without_a_leading_zero() {
        assert_eq!(clock_label(time(9, 5, 0, 0)), "9:05 AM");
    }

    #[test]
    fn writes_an_afternoon_time_on_the_twelve_hour_clock() {
        assert_eq!(clock_label(time(14, 27, 0, 0)), "2:27 PM");
    }

    #[test]
    fn writes_noon_and_midnight_as_twelve() {
        assert_eq!(
            (
                clock_label(time(12, 0, 0, 0)),
                clock_label(time(0, 30, 0, 0))
            ),
            ("12:00 PM".to_owned(), "12:30 AM".to_owned())
        );
    }
}
