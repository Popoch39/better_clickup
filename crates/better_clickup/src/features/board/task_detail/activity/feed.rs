//! What happened to a Task, in the order it happened and day by day: its creation, each Status
//! it moved to, and its Comments. ClickUp does not say who moved a Task, only when.

use std::time::SystemTime;

use clickup::{Comment, StatusVisit, Task, User};
use jiff::civil::Date;

/// One thing that happened to a Task.
#[derive(Debug, PartialEq)]
pub enum ActivityEntry<'a> {
    /// `creator`, if ClickUp said who, created the Task `at`.
    Created {
        creator: Option<&'a User>,
        at: SystemTime,
    },
    /// The Task left the Status `from` for `to`, when `to` says.
    StatusChanged {
        from: &'a StatusVisit,
        to: &'a StatusVisit,
    },
    Comment(&'a Comment),
}

impl ActivityEntry<'_> {
    /// When it happened, unless ClickUp sent a date that does not read.
    fn at(&self) -> Option<SystemTime> {
        match self {
            Self::Created { at, .. } => Some(*at),
            Self::StatusChanged { to, .. } => Some(to.since),
            Self::Comment(comment) => comment.date,
        }
    }
}

/// What happened to a Task on one day, in the order it happened.
#[derive(Debug, PartialEq)]
pub struct ActivityDay<'a> {
    pub day: Date,
    pub entries: Vec<ActivityEntry<'a>>,
}

/// What happened to `task`, the oldest first, under each day it happened on as `day_of` places
/// an instant: its creation, each Status of its `history` it moved to, and its `comments`.
/// What happened at the same time keeps that order. A Comment without a date comes last, on
/// `today`, as does what `day_of` cannot place.
pub fn activity_days<'a>(
    task: &'a Task,
    history: &'a [StatusVisit],
    comments: &'a [Comment],
    today: Date,
    day_of: impl Fn(SystemTime) -> Option<Date>,
) -> Vec<ActivityDay<'a>> {
    let mut entries = entries(task, history, comments);
    // Stable: at the same time, the creation comes before a move, and a move before a Comment.
    entries.sort_by_key(|entry| {
        let at = entry.at();
        (at.is_none(), at)
    });
    let mut days: Vec<ActivityDay<'a>> = Vec::new();
    for entry in entries {
        let day = entry.at().and_then(&day_of).unwrap_or(today);
        match days.last_mut() {
            Some(last) if last.day == day => last.entries.push(entry),
            _ => days.push(ActivityDay {
                day,
                entries: vec![entry],
            }),
        }
    }
    days
}

/// The creation of `task`, the moves of its `history` and its `comments`, in no order. The
/// first Status of the history is where the Task started, or stood when ClickUp started
/// recording its Statuses: no move.
fn entries<'a>(
    task: &'a Task,
    history: &'a [StatusVisit],
    comments: &'a [Comment],
) -> Vec<ActivityEntry<'a>> {
    let created = task.created_at.map(|at| ActivityEntry::Created {
        creator: task.creator.as_ref(),
        at,
    });
    let moves = history.windows(2).map(|pair| ActivityEntry::StatusChanged {
        from: &pair[0],
        to: &pair[1],
    });
    created
        .into_iter()
        .chain(moves)
        .chain(comments.iter().map(ActivityEntry::Comment))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::civil::date;

    use super::*;
    use crate::features::board::fixtures::{task, user};

    const HOUR: u64 = 3_600;
    const DAY: u64 = 24 * HOUR;

    /// `seconds` after the start of the first day of the tests.
    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// The day of `instant`, counted in whole days from the start of December 1, 1970.
    fn day_of(instant: SystemTime) -> Option<Date> {
        let seconds = instant
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_secs();
        let days = i8::try_from(seconds / DAY).ok()?;
        Some(date(1970, 12, 1 + days))
    }

    fn visit(status: &str, seconds: u64) -> StatusVisit {
        StatusVisit {
            status: status.to_owned(),
            color: None,
            since: at(seconds),
        }
    }

    fn comment(id: &str, date: Option<SystemTime>) -> Comment {
        Comment {
            id: id.to_owned(),
            author: user("ada", "Ada"),
            date,
            text: format!("Comment {id}"),
            images: Vec::new(),
            reply_count: 0,
            mentions: Vec::new(),
            assignment: None,
        }
    }

    fn created_at(seconds: u64) -> Task {
        let mut created = task("a", "open", 0.);
        created.created_at = Some(at(seconds));
        created
    }

    #[test]
    fn a_task_created_and_left_alone_shows_its_creation_alone() {
        let a = created_at(HOUR);

        let days = activity_days(&a, &[], &[], date(1970, 12, 9), day_of);

        assert_eq!(
            days,
            [ActivityDay {
                day: date(1970, 12, 1),
                entries: vec![ActivityEntry::Created {
                    creator: None,
                    at: at(HOUR),
                }],
            }]
        );
    }

    #[test]
    fn each_status_after_the_first_is_a_move_from_the_one_before() {
        let a = task("a", "done", 0.);
        let history = [
            visit("open", 0),
            visit("doing", HOUR),
            visit("done", 2 * HOUR),
        ];

        let days = activity_days(&a, &history, &[], date(1970, 12, 9), day_of);

        let moves: Vec<(&str, &str)> = days[0]
            .entries
            .iter()
            .filter_map(|entry| match entry {
                ActivityEntry::StatusChanged { from, to } => {
                    Some((from.status.as_str(), to.status.as_str()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(moves, [("open", "doing"), ("doing", "done")]);
    }

    #[test]
    fn moves_and_comments_interleave_in_the_order_they_happened() {
        let a = created_at(0);
        let history = [visit("open", 0), visit("done", 2 * HOUR)];
        let comments = [
            comment("c1", Some(at(HOUR))),
            comment("c2", Some(at(3 * HOUR))),
        ];

        let days = activity_days(&a, &history, &comments, date(1970, 12, 9), day_of);

        assert_eq!(
            days[0].entries,
            [
                ActivityEntry::Created {
                    creator: None,
                    at: at(0)
                },
                ActivityEntry::Comment(&comments[0]),
                ActivityEntry::StatusChanged {
                    from: &history[0],
                    to: &history[1]
                },
                ActivityEntry::Comment(&comments[1]),
            ]
        );
    }

    #[test]
    fn what_happened_on_another_day_goes_under_that_day() {
        let a = created_at(HOUR);
        let comments = [comment("c1", Some(at(DAY + HOUR)))];

        let days = activity_days(&a, &[], &comments, date(1970, 12, 9), day_of);

        let shown: Vec<(Date, usize)> = days
            .iter()
            .map(|day| (day.day, day.entries.len()))
            .collect();
        assert_eq!(shown, [(date(1970, 12, 1), 1), (date(1970, 12, 2), 1)]);
    }

    #[test]
    fn a_comment_without_a_date_comes_last_on_today() {
        let a = created_at(HOUR);
        let comments = [comment("c1", None)];

        let days = activity_days(&a, &[], &comments, date(1970, 12, 9), day_of);

        let last = days.last().expect("the activity has days");
        assert_eq!(
            (last.day, &last.entries),
            (
                date(1970, 12, 9),
                &vec![ActivityEntry::Comment(&comments[0])]
            )
        );
    }

    #[test]
    fn the_creator_of_the_task_is_who_created_it() {
        let mut a = created_at(HOUR);
        a.creator = Some(user("hb", "Hortense"));

        let days = activity_days(&a, &[], &[], date(1970, 12, 9), day_of);

        assert_eq!(
            days[0].entries,
            [ActivityEntry::Created {
                creator: a.creator.as_ref(),
                at: at(HOUR)
            }]
        );
    }
}
