//! Between the instants ClickUp keeps the dates of a Task as and the days the picker shows.

use std::time::SystemTime;

use jiff::ZonedDateTime;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

use super::day_range::DayRange;
use crate::features::board::task_edit::TaskDates;

/// The time of day of a date picked for a Task that had none: noon, which stays on the same day
/// for whoever reads it in another time zone.
const NEW_DATE_TIME: Time = Time::constant(12, 0, 0, 0);

/// The days of `dates` on the local calendar.
pub fn day_range(dates: TaskDates) -> DayRange {
    DayRange {
        start: dates.start.and_then(local_day),
        due: dates.due.and_then(local_day),
    }
}

/// The dates of a Task that took the days `range` and had `before`: a date whose day is
/// unchanged keeps its instant, a moved one the time of day it had.
pub fn task_dates(range: DayRange, before: TaskDates) -> TaskDates {
    TaskDates {
        start: instant_for(range.start, before.start),
        due: instant_for(range.due, before.due),
    }
}

/// The instant of `day`, given the instant `before` the date had: `before` itself on that day,
/// else `day` at the time of day of `before`, or at noon.
fn instant_for(day: Option<Date>, before: Option<SystemTime>) -> Option<SystemTime> {
    let day = day?;
    let before_zoned = before.and_then(|instant| ZonedDateTime::try_from(instant).ok());
    if before_zoned
        .as_ref()
        .is_some_and(|zoned| zoned.date() == day)
    {
        return before;
    }
    let time = before_zoned.map_or(NEW_DATE_TIME, |zoned| zoned.time());
    let zoned = day
        .to_datetime(time)
        .to_zoned_datetime(TimeZone::system())
        .ok()?;
    SystemTime::try_from(zoned).ok()
}

/// The day of `instant` on the local calendar.
fn local_day(instant: SystemTime) -> Option<Date> {
    Some(ZonedDateTime::try_from(instant).ok()?.date())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn local(day: Date, hour: i8, minute: i8) -> SystemTime {
        let zoned = day
            .at(hour, minute, 0, 0)
            .to_zoned_datetime(TimeZone::system())
            .expect("the time is on the calendar");
        SystemTime::try_from(zoned).expect("the instant is a system time")
    }

    #[test]
    fn a_day_left_alone_keeps_its_instant() {
        let before = TaskDates {
            start: None,
            due: Some(local(date(2026, 12, 9), 16, 45)),
        };

        let after = task_dates(day_range(before), before);

        assert_eq!(after, before);
    }

    #[test]
    fn a_moved_day_keeps_its_time_of_day() {
        let before = TaskDates {
            start: None,
            due: Some(local(date(2026, 12, 9), 16, 45)),
        };
        let range = DayRange {
            start: None,
            due: Some(date(2026, 12, 11)),
        };

        let after = task_dates(range, before);

        assert_eq!(after.due, Some(local(date(2026, 12, 11), 16, 45)));
    }

    #[test]
    fn a_new_date_falls_at_noon() {
        let range = DayRange {
            start: Some(date(2026, 12, 3)),
            due: None,
        };

        let after = task_dates(range, TaskDates::default());

        assert_eq!(after.start, Some(local(date(2026, 12, 3), 12, 0)));
        assert_eq!(after.due, None);
    }
}
