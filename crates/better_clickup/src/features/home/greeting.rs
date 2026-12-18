//! The header of Home: the date, and a greeting to the Authorized User for the time of day.

use jiff::civil::Date;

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

/// `day` as the header writes it: "Thursday, December 10".
pub fn date_line(day: Date) -> String {
    day.strftime("%A, %B %-d").to_string()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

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
