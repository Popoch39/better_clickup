//! The month the calendar of the date picker shows, laid out as six weeks from a Monday, and the
//! quick picks beside it.

use jiff::ToSpan as _;
use jiff::civil::{Date, Weekday};

/// How many days the calendar shows: six weeks, whatever the month, so that it never changes
/// height.
pub const DAYS_SHOWN: usize = 42;
/// The days of the week as the head of the calendar names them, from Monday.
pub const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

/// A month of the calendar, known by its first day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month {
    first: Date,
}

impl Month {
    /// The month `day` falls in.
    pub fn of(day: Date) -> Self {
        Self {
            first: day.first_of_month(),
        }
    }

    pub fn contains(self, day: Date) -> bool {
        day.year() == self.first.year() && day.month() == self.first.month()
    }

    /// The month `months` after this one, or before it when negative; this one at the end of
    /// the calendar.
    pub fn step(self, months: i32) -> Self {
        Self {
            first: self
                .first
                .checked_add(months.months())
                .unwrap_or(self.first),
        }
    }

    /// A number that grows with the months, to tell them apart and in order.
    pub fn key(self) -> i32 {
        i32::from(self.first.year()) * 12 + i32::from(self.first.month())
    }

    /// The name of the month, "December".
    pub fn name(self) -> String {
        self.first.strftime("%B").to_string()
    }

    pub fn year(self) -> i16 {
        self.first.year()
    }

    pub fn first(self) -> Date {
        self.first
    }

    /// The days the calendar shows, week by week from the Monday on or before the first of the
    /// month.
    pub fn days(self) -> impl Iterator<Item = Date> {
        let lead = i64::from(self.first.weekday().to_monday_zero_offset());
        let monday = self.first.checked_sub(lead.days()).unwrap_or(self.first);
        monday.series(1.day()).take(DAYS_SHOWN)
    }
}

/// A number for `day` that tells it from every other, such as 20261203, to key what is kept
/// across renders for that day.
pub fn day_key(day: Date) -> u64 {
    let key = i64::from(day.year()) * 10_000 + i64::from(day.month()) * 100 + i64::from(day.day());
    u64::try_from(key).unwrap_or_default()
}

/// A day the picker offers in one click, under its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickPick {
    pub label: &'static str,
    pub day: Date,
}

/// The days offered in one click from `today`: today, tomorrow, the weekend (Saturday, or
/// today during it), next Monday and two weeks on.
pub fn quick_picks(today: Date) -> [QuickPick; 5] {
    let in_days = |days: i64| today.checked_add(days.days()).unwrap_or(today);
    let offset = i64::from(today.weekday().to_monday_zero_offset());
    let saturday = i64::from(Weekday::Saturday.to_monday_zero_offset());
    let weekend = in_days((saturday - offset).max(0));
    let next_monday = in_days(7 - offset);
    [
        QuickPick {
            label: "Today",
            day: today,
        },
        QuickPick {
            label: "Tomorrow",
            day: in_days(1),
        },
        QuickPick {
            label: "This weekend",
            day: weekend,
        },
        QuickPick {
            label: "Next week",
            day: next_monday,
        },
        QuickPick {
            label: "In 2 weeks",
            day: in_days(14),
        },
    ]
}

/// How a quick pick tells its day beside its name: the day of the week within the coming week,
/// "Sat", or the date beyond it, "Dec 31".
pub fn quick_pick_hint(day: Date, today: Date) -> String {
    let within_week = today.until(day).is_ok_and(|span| span.get_days() < 7);
    if within_week {
        day.strftime("%a").to_string()
    } else {
        day.strftime("%b %-d").to_string()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn the_calendar_starts_on_the_monday_on_or_before_the_first() {
        let days: Vec<Date> = Month::of(date(2026, 12, 17)).days().collect();

        assert_eq!(days.len(), DAYS_SHOWN);
        assert_eq!(days[0], date(2026, 11, 30));
        assert_eq!(days[2], date(2026, 12, 2));
    }

    #[test]
    fn a_month_starting_on_a_monday_starts_on_its_first() {
        let days: Vec<Date> = Month::of(date(2027, 2, 10)).days().collect();

        assert_eq!(days[0], date(2027, 2, 1));
    }

    #[test]
    fn stepping_crosses_the_years() {
        let december = Month::of(date(2026, 12, 31));

        assert_eq!(december.step(1), Month::of(date(2027, 1, 1)));
        assert_eq!(december.step(-12), Month::of(date(2025, 12, 1)));
        assert!(december.step(1).key() > december.key());
    }

    #[test]
    fn the_quick_picks_land_on_their_days() {
        // A Thursday.
        let today = date(2026, 12, 17);

        let days = quick_picks(today).map(|pick| pick.day);

        assert_eq!(
            days,
            [
                today,
                date(2026, 12, 18),
                date(2026, 12, 19),
                date(2026, 12, 21),
                date(2026, 12, 31),
            ]
        );
    }

    #[test]
    fn the_weekend_is_today_during_it() {
        let sunday = date(2026, 12, 20);

        assert_eq!(quick_picks(sunday)[2].day, sunday);
    }

    #[test]
    fn a_quick_pick_names_the_weekday_within_a_week_and_the_date_beyond() {
        let today = date(2026, 12, 17);

        assert_eq!(quick_pick_hint(date(2026, 12, 19), today), "Sat");
        assert_eq!(quick_pick_hint(date(2026, 12, 31), today), "Dec 31");
    }
}
