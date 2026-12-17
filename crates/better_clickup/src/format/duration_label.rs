//! A length of time as the Spatial design writes it, "2h 30m", and the way a user types one in:
//! "2h 30m", "2h30", "1.5h", "90m" or "3", a bare number counting hours as in ClickUp.

use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// `duration` in hours and minutes, rounded to the nearest minute: "2h 30m", "3h", "45m";
/// "0m" under half a minute.
pub fn duration_label(duration: Duration) -> String {
    let minutes = (duration.as_secs() + MINUTE / 2) / MINUTE;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// The length of time `typed` says, read whatever its case and spaces: numbers each followed
/// by a unit, hours (`h`) or minutes (`m`), a number after hours without a unit counting
/// minutes, and a bare number counting hours. None when it does not read, or says no time at all.
pub fn parse_duration(typed: &str) -> Option<Duration> {
    let typed = typed.trim().to_lowercase().replace(',', ".");
    let mut rest = typed.as_str();
    let mut seconds = 0.;
    let mut after_hours = false;
    while !rest.trim_start().is_empty() {
        rest = rest.trim_start();
        let number_end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let number: f64 = rest[..number_end].parse().ok()?;
        rest = rest[number_end..].trim_start();
        let unit_end = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let unit = &rest[..unit_end];
        rest = &rest[unit_end..];
        let unit_seconds = match unit {
            "h" | "hr" | "hrs" | "hour" | "hours" => HOUR,
            "m" | "min" | "mins" | "minute" | "minutes" => MINUTE,
            "" if after_hours => MINUTE,
            "" if rest.trim_start().is_empty() => HOUR,
            _ => return None,
        };
        after_hours = unit_seconds == HOUR;
        seconds += number * unit_seconds as f64;
    }
    let duration = Duration::try_from_secs_f64(seconds).ok()?;
    // Rounded to the minute, as it shows.
    let minutes = (duration.as_secs() + MINUTE / 2) / MINUTE;
    (minutes > 0).then(|| Duration::from_secs(minutes * MINUTE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes(minutes: u64) -> Duration {
        Duration::from_secs(minutes * MINUTE)
    }

    #[test]
    fn writes_hours_and_minutes() {
        assert_eq!(duration_label(minutes(150)), "2h 30m");
    }

    #[test]
    fn leaves_out_a_unit_of_nothing() {
        assert_eq!(
            [duration_label(minutes(180)), duration_label(minutes(45))],
            ["3h", "45m"]
        );
    }

    #[test]
    fn rounds_to_the_nearest_minute() {
        assert_eq!(duration_label(Duration::from_secs(89)), "1m");
    }

    #[test]
    fn reads_hours_and_minutes_with_or_without_spaces() {
        assert_eq!(
            [parse_duration("2h 30m"), parse_duration("2H30M")],
            [Some(minutes(150)); 2]
        );
    }

    #[test]
    fn reads_decimal_hours_with_a_point_or_a_comma() {
        assert_eq!(
            [parse_duration("1.5h"), parse_duration("1,5 h")],
            [Some(minutes(90)); 2]
        );
    }

    #[test]
    fn reads_a_bare_number_as_hours() {
        assert_eq!(parse_duration(" 3 "), Some(minutes(180)));
    }

    #[test]
    fn reads_a_bare_number_after_hours_as_minutes() {
        assert_eq!(parse_duration("2h 30"), Some(minutes(150)));
    }

    #[test]
    fn reads_long_unit_names() {
        assert_eq!(parse_duration("1 hour 5 minutes"), Some(minutes(65)));
    }

    #[test]
    fn refuses_what_does_not_read() {
        assert_eq!(
            [
                parse_duration("soon"),
                parse_duration("2d"),
                parse_duration("")
            ],
            [None; 3]
        );
    }

    #[test]
    fn refuses_no_time_at_all() {
        assert_eq!(parse_duration("0m"), None);
    }
}
