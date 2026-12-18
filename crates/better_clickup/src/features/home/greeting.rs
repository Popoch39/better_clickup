//! The header of Home: the date, and a greeting to the Authorized User for the time of day.

use std::time::Duration;

use jiff::ZonedDateTime;
use jiff::civil::Date;

use super::midnight::until_next_midnight;

/// The hour the morning starts at, and the hours the afternoon and the evening start at, on the
/// local clock. The night before the morning still greets as the evening.
const MORNING_HOUR: i8 = 5;
const AFTERNOON_HOUR: i8 = 12;
const EVENING_HOUR: i8 = 18;

/// The greeting at `hour` of the local clock to the user named `username`, by the first word
/// of their name: "Good morning, John". A blank name greets no one by name.
pub fn greeting(username: &str, hour: i8) -> String {
    let time_of_day = match hour {
        MORNING_HOUR..AFTERNOON_HOUR => "morning",
        AFTERNOON_HOUR..EVENING_HOUR => "afternoon",
        _ => "evening",
    };
    match username.split_whitespace().next() {
        Some(first_name) => format!("Good {time_of_day}, {first_name}"),
        None => format!("Good {time_of_day}"),
    }
}

/// How long from `now` until the header reads otherwise: until the next hour the greeting
/// changes at, or until the next midnight, which dates it the day after.
pub fn until_the_header_changes(now: &ZonedDateTime) -> Duration {
    [MORNING_HOUR, AFTERNOON_HOUR, EVENING_HOUR]
        .into_iter()
        .find(|&hour| now.hour() < hour)
        .and_then(|hour| {
            let turn = now.date().at(hour, 0, 0, 0);
            turn.to_zoned_datetime(now.time_zone().clone()).ok()
        })
        .and_then(|turn| Duration::try_from(now.duration_until(&turn)).ok())
        .unwrap_or_else(|| until_next_midnight(now))
}

/// `day` as the header writes it: "Thursday, December 10".
pub fn date_line(day: Date) -> String {
    day.strftime("%A, %B %-d").to_string()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    use super::*;

    fn at(hour: i8, minute: i8, second: i8) -> ZonedDateTime {
        date(2026, 12, 10)
            .at(hour, minute, second, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .expect("the time exists in UTC")
    }

    fn hours(hours: u64) -> Duration {
        Duration::from_secs(hours * 60 * 60)
    }

    #[test]
    fn the_header_changes_as_the_afternoon_starts() {
        assert_eq!(
            until_the_header_changes(&at(9, 30, 0)),
            hours(2) + Duration::from_secs(30 * 60)
        );
    }

    #[test]
    fn the_header_changes_as_the_evening_starts() {
        assert_eq!(until_the_header_changes(&at(12, 0, 0)), hours(6));
    }

    #[test]
    fn the_header_changes_as_the_morning_starts() {
        assert_eq!(until_the_header_changes(&at(2, 0, 0)), hours(3));
    }

    #[test]
    fn in_the_evening_the_header_changes_at_midnight() {
        assert_eq!(until_the_header_changes(&at(19, 0, 0)), hours(5));
        assert_eq!(
            until_the_header_changes(&at(23, 59, 30)),
            Duration::from_secs(30)
        );
    }

    #[test]
    fn greets_the_user_by_their_first_name() {
        assert_eq!(greeting("John Doe", 9), "Good morning, John");
    }

    #[test]
    fn greets_for_the_time_of_day() {
        let greetings = [5, 11, 12, 17, 18, 23, 0, 4].map(|hour| greeting("Maya", hour));

        assert_eq!(
            greetings,
            [
                "Good morning, Maya",
                "Good morning, Maya",
                "Good afternoon, Maya",
                "Good afternoon, Maya",
                "Good evening, Maya",
                "Good evening, Maya",
                "Good evening, Maya",
                "Good evening, Maya",
            ]
        );
    }

    #[test]
    fn a_blank_name_is_greeted_without_one() {
        assert_eq!(greeting("  ", 14), "Good afternoon");
    }

    #[test]
    fn the_date_names_the_day_of_the_week_and_the_month() {
        assert_eq!(date_line(date(2026, 12, 10)), "Thursday, December 10");
    }
}
