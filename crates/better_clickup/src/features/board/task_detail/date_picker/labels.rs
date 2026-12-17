//! How the dates of a Task read: on the chip that opens the date picker, and in the fields of the
//! picker itself.

use std::time::SystemTime;

use clickup::Task;
use jiff::civil::Date;

use crate::features::board::due_date::{DueDate, DueTone, calendar_label, day_label, local_date};

/// What the chip of the dates of a Task says.
#[derive(Debug, Clone, PartialEq)]
pub enum DatesLabel {
    /// The Task has no date.
    None,
    /// The Task starts on a day and is due on none: "Starts Dec 3".
    Start(String),
    /// The Task is due on a day, alone: "Dec 9 · Overdue".
    Due { label: String, tone: DueTone },
    /// The Task takes the days from its start to its due date: "Dec 3", then "Dec 16" in the
    /// tone of the due date.
    Range {
        start: String,
        due: String,
        tone: DueTone,
    },
}

impl DatesLabel {
    /// How the dates of `task` read on `today`, for a Task that is `done` or not.
    pub fn of(task: &Task, done: bool, today: Date) -> Self {
        let start = task.start_date.and_then(|start| start_label(start, today));
        let due = task.due_date.and_then(|due| DueDate::new(due, done, today));
        match (start, due) {
            (None, None) => Self::None,
            (Some(start), None) => Self::Start(format!("Starts {start}")),
            (None, Some(due)) => Self::Due {
                label: due.label.to_string(),
                tone: due.tone,
            },
            (Some(start), Some(due)) => Self::Range {
                start,
                due: due.short_label.to_string(),
                tone: due.tone,
            },
        }
    }
}

fn start_label(start: SystemTime, today: Date) -> Option<String> {
    Some(day_label(local_date(start)?, today))
}

/// How a field of the picker names `day`: "Today", "Tomorrow", or the day of the week and the
/// date, "Thu, Dec 3", and the year when it is not this one.
pub fn field_label(day: Date, today: Date) -> String {
    let near = [Some(today), today.tomorrow().ok(), today.yesterday().ok()].contains(&Some(day));
    if near {
        day_label(day, today)
    } else {
        format!("{}, {}", day.strftime("%a"), calendar_label(day, today))
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    use super::*;
    use crate::features::board::fixtures::task;

    const TODAY: Date = date(2026, 12, 10);

    fn noon(day: Date) -> SystemTime {
        let zoned = day
            .at(12, 0, 0, 0)
            .to_zoned_datetime(TimeZone::system())
            .expect("noon is on the calendar");
        SystemTime::try_from(zoned).expect("noon is a system time")
    }

    fn dated(start: Option<Date>, due: Option<Date>) -> Task {
        let mut task = task("a", "to do", 0.);
        task.start_date = start.map(noon);
        task.due_date = due.map(noon);
        task
    }

    #[test]
    fn a_task_without_dates_says_so() {
        assert_eq!(
            DatesLabel::of(&dated(None, None), false, TODAY),
            DatesLabel::None
        );
    }

    #[test]
    fn a_start_alone_says_when_it_starts() {
        let label = DatesLabel::of(&dated(Some(date(2026, 12, 3)), None), false, TODAY);

        assert_eq!(label, DatesLabel::Start("Starts Dec 3".to_owned()));
    }

    #[test]
    fn a_due_date_alone_reads_as_on_the_card() {
        let label = DatesLabel::of(&dated(None, Some(date(2026, 12, 9))), false, TODAY);

        assert_eq!(
            label,
            DatesLabel::Due {
                label: "Dec 9 · Overdue".to_owned(),
                tone: DueTone::Overdue,
            }
        );
    }

    #[test]
    fn a_range_leaves_overdue_to_the_colour() {
        let task = dated(Some(date(2026, 12, 3)), Some(date(2026, 12, 9)));

        let label = DatesLabel::of(&task, false, TODAY);

        assert_eq!(
            label,
            DatesLabel::Range {
                start: "Dec 3".to_owned(),
                due: "Dec 9".to_owned(),
                tone: DueTone::Overdue,
            }
        );
    }

    #[test]
    fn a_field_names_today_and_dates_the_other_days() {
        assert_eq!(field_label(TODAY, TODAY), "Today");
        assert_eq!(field_label(date(2026, 12, 3), TODAY), "Thu, Dec 3");
        assert_eq!(field_label(date(2027, 1, 4), TODAY), "Mon, Jan 4, 2027");
    }
}
