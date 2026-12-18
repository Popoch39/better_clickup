//! When the next local day starts, which sorts the Tasks of Home into their new buckets.

use std::time::Duration;

use jiff::ZonedDateTime;

/// How long to wait when the calendar cannot place the next midnight, before looking again.
const FALLBACK_WAIT: Duration = Duration::from_secs(60 * 60);

/// How long from `now` until the next day starts on its calendar.
pub fn until_next_midnight(now: &ZonedDateTime) -> Duration {
    now.date()
        .tomorrow()
        .ok()
        .and_then(|tomorrow| tomorrow.to_zoned_datetime(now.time_zone().clone()).ok())
        .and_then(|midnight| Duration::try_from(now.duration_until(&midnight)).ok())
        .unwrap_or(FALLBACK_WAIT)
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

    #[test]
    fn the_next_midnight_is_the_start_of_tomorrow() {
        assert_eq!(
            until_next_midnight(&at(23, 59, 30)),
            Duration::from_secs(30)
        );
    }

    #[test]
    fn at_midnight_the_next_one_is_a_day_away() {
        assert_eq!(
            until_next_midnight(&at(0, 0, 0)),
            Duration::from_secs(24 * 60 * 60)
        );
    }

    #[test]
    fn the_next_midnight_crosses_the_end_of_a_year() {
        let new_year_eve = date(2026, 12, 31)
            .at(22, 0, 0, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .expect("the time exists in UTC");

        assert_eq!(
            until_next_midnight(&new_year_eve),
            Duration::from_secs(2 * 60 * 60)
        );
    }
}
