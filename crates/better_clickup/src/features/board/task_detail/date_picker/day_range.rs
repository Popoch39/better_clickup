//! The days a Task takes on the local calendar, from its start to its due date, and what picking a
//! day in the date picker makes of them.

use jiff::ToSpan as _;
use jiff::civil::Date;

/// Which of the two dates of a Task the picker sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateSlot {
    Start,
    Due,
}

impl DateSlot {
    /// The other slot, which Tab switches to.
    pub fn other(self) -> Self {
        match self {
            Self::Start => Self::Due,
            Self::Due => Self::Start,
        }
    }
}

/// The start and the due day of a Task, each none when it has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DayRange {
    pub start: Option<Date>,
    pub due: Option<Date>,
}

/// What picking a day makes of the days of a Task, and the slot the picker goes on with: none
/// once both are set as the user meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub range: DayRange,
    pub next: Option<DateSlot>,
}

/// How a day of the calendar sits in a span of days, which draws the band behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// Outside the span, or the span is that one day.
    None,
    /// Strictly between its ends: the band crosses the whole day.
    Through,
    /// Its first day: the band leaves it to the right.
    From,
    /// Its last day: the band comes into it from the left.
    To,
}

impl DayRange {
    pub fn get(self, slot: DateSlot) -> Option<Date> {
        match slot {
            DateSlot::Start => self.start,
            DateSlot::Due => self.due,
        }
    }

    /// The range without the date of `slot`.
    pub fn cleared(self, slot: DateSlot) -> Self {
        match slot {
            DateSlot::Start => Self {
                start: None,
                ..self
            },
            DateSlot::Due => Self { due: None, ..self },
        }
    }

    /// Picks `day` for `slot`. A start picked goes on to the due date; a start past the due
    /// date carries the due date along, as far after it as it was. A due date picked ends the
    /// pick, unless it falls before the start: then it starts the range again, and the picker
    /// stays on the due date.
    pub fn pick(self, slot: DateSlot, day: Date) -> Pick {
        match slot {
            DateSlot::Start => Pick {
                range: Self {
                    start: Some(day),
                    due: self.due.map(|due| self.due_after_start_moved(due, day)),
                },
                next: Some(DateSlot::Due),
            },
            DateSlot::Due => match self.start {
                Some(start) if day < start => Pick {
                    range: Self {
                        start: Some(day),
                        ..self
                    },
                    next: Some(DateSlot::Due),
                },
                _ => Pick {
                    range: Self {
                        due: Some(day),
                        ..self
                    },
                    next: None,
                },
            },
        }
    }

    /// Where `due` goes once the start moves to `start`: where it is, unless the start passed
    /// it, which carries it along.
    fn due_after_start_moved(self, due: Date, start: Date) -> Date {
        if due >= start {
            return due;
        }
        let Some(span) = self.start.and_then(|old| old.until(due).ok()) else {
            return start;
        };
        start.checked_add(span).unwrap_or(start)
    }

    /// The span the calendar shows as the user hovers `hovered` while setting `slot`: from the
    /// start to the day hovered, or from it to the due date. None when the day hovered would not
    /// end a span there.
    pub fn preview(self, slot: DateSlot, hovered: Date) -> Option<(Date, Date)> {
        match slot {
            DateSlot::Due => self
                .start
                .filter(|start| *start <= hovered)
                .map(|start| (start, hovered)),
            DateSlot::Start => self
                .due
                .filter(|due| hovered <= *due)
                .map(|due| (hovered, due)),
        }
    }

    /// The span from the start to the due date, when the Task has both.
    pub fn span(self) -> Option<(Date, Date)> {
        Some((self.start?, self.due?))
    }
}

/// How `day` sits in the span from `first` to `last`.
pub fn band((first, last): (Date, Date), day: Date) -> Band {
    if first == last || day < first || day > last {
        Band::None
    } else if day == first {
        Band::From
    } else if day == last {
        Band::To
    } else {
        Band::Through
    }
}

/// How long the span from `first` to `last` is, both days counted: "1 day", "5 days", or in
/// weeks when it makes whole ones.
pub fn length_label((first, last): (Date, Date)) -> Option<String> {
    let days = i64::from(first.until(last).ok()?.get_days()) + 1;
    Some(match days {
        1 => "1 day".to_owned(),
        7 => "1 week".to_owned(),
        _ if days % 7 == 0 => format!("{} weeks", days / 7),
        _ => format!("{days} days"),
    })
}

/// `day` moved by `days`, or left where it is at the end of the calendar.
pub fn shifted(day: Date, days: i32) -> Date {
    day.checked_add(days.days()).unwrap_or(day)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn range(start: Option<Date>, due: Option<Date>) -> DayRange {
        DayRange { start, due }
    }

    #[test]
    fn picking_a_start_goes_on_to_the_due_date() {
        let pick = DayRange::default().pick(DateSlot::Start, date(2026, 12, 3));

        assert_eq!(pick.range, range(Some(date(2026, 12, 3)), None));
        assert_eq!(pick.next, Some(DateSlot::Due));
    }

    #[test]
    fn picking_a_due_date_ends_the_pick() {
        let pick = range(Some(date(2026, 12, 3)), None).pick(DateSlot::Due, date(2026, 12, 16));

        assert_eq!(
            pick.range,
            range(Some(date(2026, 12, 3)), Some(date(2026, 12, 16)))
        );
        assert_eq!(pick.next, None);
    }

    #[test]
    fn a_due_date_before_the_start_starts_the_range_again() {
        let pick = range(Some(date(2026, 12, 10)), None).pick(DateSlot::Due, date(2026, 12, 4));

        assert_eq!(pick.range, range(Some(date(2026, 12, 4)), None));
        assert_eq!(pick.next, Some(DateSlot::Due));
    }

    #[test]
    fn a_start_past_the_due_date_carries_it_along() {
        let before = range(Some(date(2026, 12, 3)), Some(date(2026, 12, 5)));

        let pick = before.pick(DateSlot::Start, date(2026, 12, 20));

        assert_eq!(pick.range.due, Some(date(2026, 12, 22)));
    }

    #[test]
    fn a_start_before_the_due_date_leaves_it_alone() {
        let before = range(Some(date(2026, 12, 3)), Some(date(2026, 12, 16)));

        let pick = before.pick(DateSlot::Start, date(2026, 12, 8));

        assert_eq!(pick.range.due, Some(date(2026, 12, 16)));
    }

    #[test]
    fn a_first_start_past_the_due_date_falls_on_the_same_day() {
        let pick = range(None, Some(date(2026, 12, 5))).pick(DateSlot::Start, date(2026, 12, 9));

        assert_eq!(pick.range.due, Some(date(2026, 12, 9)));
    }

    #[test]
    fn hovering_while_setting_the_due_date_previews_from_the_start() {
        let start = date(2026, 12, 3);
        let dates = range(Some(start), None);

        assert_eq!(
            dates.preview(DateSlot::Due, date(2026, 12, 7)),
            Some((start, date(2026, 12, 7)))
        );
        assert_eq!(dates.preview(DateSlot::Due, date(2026, 12, 1)), None);
    }

    #[test]
    fn hovering_while_setting_the_start_previews_to_the_due_date() {
        let due = date(2026, 12, 16);
        let dates = range(None, Some(due));

        assert_eq!(
            dates.preview(DateSlot::Start, date(2026, 12, 9)),
            Some((date(2026, 12, 9), due))
        );
        assert_eq!(dates.preview(DateSlot::Start, date(2026, 12, 17)), None);
    }

    #[test]
    fn the_band_runs_from_the_first_day_to_the_last() {
        let span = (date(2026, 12, 3), date(2026, 12, 6));

        assert_eq!(band(span, date(2026, 12, 2)), Band::None);
        assert_eq!(band(span, date(2026, 12, 3)), Band::From);
        assert_eq!(band(span, date(2026, 12, 4)), Band::Through);
        assert_eq!(band(span, date(2026, 12, 6)), Band::To);
    }

    #[test]
    fn a_span_of_one_day_has_no_band() {
        let day = date(2026, 12, 3);

        assert_eq!(band((day, day), day), Band::None);
    }

    #[test]
    fn the_length_counts_both_days() {
        assert_eq!(
            length_label((date(2026, 12, 3), date(2026, 12, 3))).as_deref(),
            Some("1 day")
        );
        assert_eq!(
            length_label((date(2026, 12, 3), date(2026, 12, 7))).as_deref(),
            Some("5 days")
        );
    }

    #[test]
    fn the_length_reads_in_weeks_when_it_makes_whole_ones() {
        assert_eq!(
            length_label((date(2026, 12, 3), date(2026, 12, 9))).as_deref(),
            Some("1 week")
        );
        assert_eq!(
            length_label((date(2026, 12, 3), date(2026, 12, 16))).as_deref(),
            Some("2 weeks")
        );
    }
}
