//! How a due date reads on a Task: how pressing it is, and its label.

use std::time::SystemTime;

use clickup::Task;
use gpui_kit::SharedString;
use jiff::ZonedDateTime;
use jiff::civil::Date;

/// A due date as a Task shows it, on the local calendar.
pub struct DueDate {
    pub label: SharedString,
    /// The label without what the tone already says, as a column of due dates shows it:
    /// "Dec 9" for a date overdue, coloured as such.
    pub short_label: SharedString,
    pub tone: DueTone,
    /// Whether the Task is due today, which a row of the List view tells apart from tomorrow.
    pub is_today: bool,
}

impl DueDate {
    /// How `due` reads on `today`, for a Task that is `done` or not; nothing for an instant
    /// the calendar cannot place.
    pub fn new(due: SystemTime, done: bool, today: Date) -> Option<Self> {
        let due = local_date(due)?;
        let tone = due_tone(due, done, today);
        Some(Self {
            label: due_label(due, tone, today).into(),
            short_label: short_due_label(due, tone, today).into(),
            tone,
            is_today: due == today,
        })
    }
}

/// The due date of `task` as it reads today, for a Task that is `done` or not; nothing for a
/// Task due on no date.
pub fn task_due_date(task: &Task, done: bool) -> Option<DueDate> {
    task.due_date
        .and_then(|due| DueDate::new(due, done, today()))
}

/// How pressing the due date of `task` is on `today`, for a Task that is `done` or not;
/// nothing for a Task due on no date.
pub fn task_due_tone(task: &Task, done: bool, today: Date) -> Option<DueTone> {
    let due = local_date(task.due_date?)?;
    Some(due_tone(due, done, today))
}

/// The day of `instant` on the local calendar; nothing for an instant it cannot place.
pub fn local_date(instant: SystemTime) -> Option<Date> {
    Some(ZonedDateTime::try_from(instant).ok()?.date())
}

/// Today on the local calendar.
pub fn today() -> Date {
    ZonedDateTime::now().date()
}

/// How pressing a due date is, which colours its pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueTone {
    Overdue,
    Soon,
    Neutral,
}

/// How pressing a Task due on `due` is on `today`, both local dates: past its date it is
/// overdue, today or tomorrow it is soon. A done Task is never pressing.
pub fn due_tone(due: Date, done: bool, today: Date) -> DueTone {
    if done {
        DueTone::Neutral
    } else if due < today {
        DueTone::Overdue
    } else if due == today || today.tomorrow().is_ok_and(|tomorrow| tomorrow == due) {
        DueTone::Soon
    } else {
        DueTone::Neutral
    }
}

/// The label of a due date of tone `tone`, as the design writes it: "Dec 9 · Overdue",
/// "Today", "Tomorrow", "Dec 16". The year shows when it is not this one.
pub fn due_label(due: Date, tone: DueTone, today: Date) -> String {
    match tone {
        DueTone::Overdue => format!("{} · Overdue", calendar_label(due, today)),
        DueTone::Soon if due == today => "Today".to_owned(),
        DueTone::Soon => "Tomorrow".to_owned(),
        DueTone::Neutral => calendar_label(due, today),
    }
}

/// The label of a due date of tone `tone` as [`due_label`] writes it, without "Overdue",
/// which a column of due dates tells by its colour.
pub fn short_due_label(due: Date, tone: DueTone, today: Date) -> String {
    match tone {
        DueTone::Overdue => calendar_label(due, today),
        DueTone::Soon | DueTone::Neutral => due_label(due, tone, today),
    }
}

/// The label of a due date past on `today` that says how late it is, as the design writes it:
/// "Dec 9 · 1 day late". The year shows when it is not this one.
pub fn late_label(due: Date, today: Date) -> String {
    let days = today.since(due).map_or(0, |late| late.get_days());
    let unit = if days == 1 { "day" } else { "days" };
    format!("{} · {days} {unit} late", calendar_label(due, today))
}

/// The name of `day` seen from `today`: "Today", "Tomorrow", "Yesterday", or its date as
/// [`calendar_label`] writes it.
pub fn day_label(day: Date, today: Date) -> String {
    if day == today {
        "Today".to_owned()
    } else if today.tomorrow().is_ok_and(|tomorrow| tomorrow == day) {
        "Tomorrow".to_owned()
    } else if today.yesterday().is_ok_and(|yesterday| yesterday == day) {
        "Yesterday".to_owned()
    } else {
        calendar_label(day, today)
    }
}

/// The month and day of `due`, and its year when it is not the year of `today`.
pub fn calendar_label(due: Date, today: Date) -> String {
    let format = if due.year() == today.year() {
        "%b %-d"
    } else {
        "%b %-d, %Y"
    };
    due.strftime(format).to_string()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const TODAY: Date = date(2026, 12, 10);

    #[test]
    fn a_date_before_today_is_overdue() {
        assert_eq!(due_tone(date(2026, 12, 9), false, TODAY), DueTone::Overdue);
        assert_eq!(due_tone(date(2025, 1, 1), false, TODAY), DueTone::Overdue);
    }

    #[test]
    fn today_and_tomorrow_are_soon() {
        assert_eq!(due_tone(TODAY, false, TODAY), DueTone::Soon);
        assert_eq!(due_tone(date(2026, 12, 11), false, TODAY), DueTone::Soon);
    }

    #[test]
    fn the_day_after_tomorrow_is_neutral() {
        assert_eq!(due_tone(date(2026, 12, 12), false, TODAY), DueTone::Neutral);
    }

    #[test]
    fn tomorrow_is_soon_across_the_end_of_a_year() {
        let new_year_eve = date(2026, 12, 31);
        assert_eq!(
            due_tone(date(2027, 1, 1), false, new_year_eve),
            DueTone::Soon
        );
        assert_eq!(
            due_tone(date(2027, 1, 2), false, new_year_eve),
            DueTone::Neutral
        );
    }

    #[test]
    fn a_done_task_is_neutral_past_its_date_and_on_it() {
        assert_eq!(due_tone(date(2026, 12, 9), true, TODAY), DueTone::Neutral);
        assert_eq!(due_tone(TODAY, true, TODAY), DueTone::Neutral);
    }

    #[test]
    fn an_overdue_date_says_so_after_the_day() {
        assert_eq!(
            due_label(date(2026, 12, 9), DueTone::Overdue, TODAY),
            "Dec 9 · Overdue"
        );
    }

    #[test]
    fn today_and_tomorrow_are_named() {
        assert_eq!(due_label(TODAY, DueTone::Soon, TODAY), "Today");
        assert_eq!(
            due_label(date(2026, 12, 11), DueTone::Soon, TODAY),
            "Tomorrow"
        );
    }

    #[test]
    fn a_later_date_is_its_month_and_day() {
        assert_eq!(
            due_label(date(2026, 12, 16), DueTone::Neutral, TODAY),
            "Dec 16"
        );
    }

    #[test]
    fn a_short_label_leaves_overdue_to_the_colour() {
        assert_eq!(
            short_due_label(date(2026, 12, 9), DueTone::Overdue, TODAY),
            "Dec 9"
        );
    }

    #[test]
    fn a_short_label_still_names_today() {
        assert_eq!(short_due_label(TODAY, DueTone::Soon, TODAY), "Today");
    }

    #[test]
    fn a_done_task_past_its_date_shows_the_date_alone() {
        assert_eq!(
            due_label(date(2026, 12, 9), DueTone::Neutral, TODAY),
            "Dec 9"
        );
    }

    #[test]
    fn a_day_near_today_is_named() {
        assert_eq!(day_label(TODAY, TODAY), "Today");
        assert_eq!(day_label(date(2026, 12, 11), TODAY), "Tomorrow");
        assert_eq!(day_label(date(2026, 12, 9), TODAY), "Yesterday");
        assert_eq!(day_label(date(2026, 12, 3), TODAY), "Dec 3");
    }

    #[test]
    fn a_date_past_says_how_many_days_late_it_is() {
        assert_eq!(late_label(date(2026, 12, 9), TODAY), "Dec 9 · 1 day late");
        assert_eq!(late_label(date(2026, 12, 1), TODAY), "Dec 1 · 9 days late");
    }

    #[test]
    fn a_date_late_from_another_year_shows_the_year() {
        assert_eq!(
            late_label(date(2025, 12, 10), TODAY),
            "Dec 10, 2025 · 365 days late"
        );
    }

    #[test]
    fn a_date_in_another_year_shows_the_year() {
        assert_eq!(
            due_label(date(2027, 1, 5), DueTone::Neutral, TODAY),
            "Jan 5, 2027"
        );
        assert_eq!(
            due_label(date(2025, 11, 30), DueTone::Overdue, TODAY),
            "Nov 30, 2025 · Overdue"
        );
    }
}
