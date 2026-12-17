//! Where the check of a row or of a card moves its Task: to the first done Status of the List,
//! or back to the Status it was at before it was checked.

use clickup::{Status, StatusKind};

/// The Status the check of a Task at `current` moves it to. A Task not done goes to the first
/// done Status, or the first closed one. A Task done goes back to `before`, the Status it was
/// at when it was checked here, when the List still has it and it is not done; else to the
/// first open Status, or the first of the List. None when the List has no such Status.
pub fn toggled_status<'a>(
    statuses: &'a [Status],
    current: &Status,
    before: Option<&str>,
) -> Option<&'a str> {
    let first_of = |kind: StatusKind| statuses.iter().find(|status| status.kind == kind);
    let target = if current.is_done() {
        let earlier = before.and_then(|name| {
            statuses
                .iter()
                .find(|status| status.name == name && !status.is_done())
        });
        earlier
            .or_else(|| first_of(StatusKind::Open))
            .or(statuses.first())
    } else {
        first_of(StatusKind::Done).or_else(|| first_of(StatusKind::Closed))
    };
    target
        .filter(|target| target.name != current.name)
        .map(|target| target.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::status_of_kind;

    fn statuses() -> Vec<Status> {
        vec![
            status_of_kind("to do", StatusKind::Open),
            status_of_kind("doing", StatusKind::Custom),
            status_of_kind("shipped", StatusKind::Done),
            status_of_kind("closed", StatusKind::Closed),
        ]
    }

    #[test]
    fn a_task_not_done_goes_to_the_first_done_status() {
        let statuses = statuses();

        assert_eq!(
            toggled_status(&statuses, &statuses[1], None),
            Some("shipped")
        );
    }

    #[test]
    fn a_task_checked_here_goes_back_to_the_status_it_was_at() {
        let statuses = statuses();

        assert_eq!(
            toggled_status(&statuses, &statuses[2], Some("doing")),
            Some("doing")
        );
    }

    #[test]
    fn a_task_done_elsewhere_goes_back_to_the_open_status() {
        let statuses = statuses();

        assert_eq!(toggled_status(&statuses, &statuses[3], None), Some("to do"));
    }

    #[test]
    fn a_status_the_list_no_longer_has_sends_the_task_to_the_open_status() {
        let statuses = statuses();

        assert_eq!(
            toggled_status(&statuses, &statuses[2], Some("gone")),
            Some("to do")
        );
    }

    #[test]
    fn a_list_without_a_done_status_closes_the_task() {
        let statuses = vec![
            status_of_kind("to do", StatusKind::Open),
            status_of_kind("closed", StatusKind::Closed),
        ];

        assert_eq!(
            toggled_status(&statuses, &statuses[0], None),
            Some("closed")
        );
    }
}
