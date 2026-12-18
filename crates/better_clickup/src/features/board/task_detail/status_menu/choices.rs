//! What the status menu lists: the Statuses of the List a query keeps, group by group in the order
//! ClickUp shows them, each group in the order of the List.

use clickup::{Status, StatusKind};

/// The groups ClickUp sorts the Statuses of a List into, in the order the menu lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    NotStarted,
    Active,
    Done,
    Closed,
}

impl Group {
    /// The group of a Status of the kind `kind`.
    pub fn of(kind: StatusKind) -> Self {
        match kind {
            StatusKind::Open => Self::NotStarted,
            StatusKind::Custom => Self::Active,
            StatusKind::Done => Self::Done,
            StatusKind::Closed => Self::Closed,
        }
    }

    /// The title over the group.
    pub fn title(self) -> &'static str {
        match self {
            Self::NotStarted => "NOT STARTED",
            Self::Active => "ACTIVE",
            Self::Done => "DONE",
            Self::Closed => "CLOSED",
        }
    }
}

/// The Statuses of `statuses` whose name holds `query`, whatever its case and the spaces around
/// it, group by group: all of them for an empty one.
pub fn matching(statuses: &[Status], query: &str) -> Vec<Status> {
    let query = query.trim().to_lowercase();
    let mut shown: Vec<Status> = statuses
        .iter()
        .filter(|status| status.name.to_lowercase().contains(&query))
        .cloned()
        .collect();
    // A stable sort: each group keeps the order of the List.
    shown.sort_by_key(|status| Group::of(status.kind));
    shown
}

/// Where the highlight starts among `shown`: on the Status `current`, else on the first.
pub fn first_highlight(shown: &[Status], current: Option<&str>) -> usize {
    shown
        .iter()
        .position(|status| Some(status.name.as_str()) == current)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::status_of_kind;

    /// A List whose done Status comes before one of its active Statuses, as a List can order them.
    fn statuses() -> Vec<Status> {
        vec![
            status_of_kind("triage", StatusKind::Open),
            status_of_kind("in progress", StatusKind::Custom),
            status_of_kind("shipped", StatusKind::Done),
            status_of_kind("to deploy", StatusKind::Custom),
            status_of_kind("closed", StatusKind::Closed),
        ]
    }

    fn names(shown: &[Status]) -> Vec<&str> {
        shown.iter().map(|status| status.name.as_str()).collect()
    }

    #[test]
    fn an_empty_query_lists_every_status_group_by_group_in_the_order_of_the_list() {
        let shown = matching(&statuses(), "  ");

        assert_eq!(
            names(&shown),
            ["triage", "in progress", "to deploy", "shipped", "closed"]
        );
    }

    #[test]
    fn a_query_keeps_the_statuses_whose_name_holds_it_whatever_its_case() {
        let shown = matching(&statuses(), "DEP");

        assert_eq!(names(&shown), ["to deploy"]);
    }

    #[test]
    fn a_query_that_names_nothing_keeps_nothing() {
        assert!(matching(&statuses(), "zzz").is_empty());
    }

    #[test]
    fn the_highlight_starts_on_the_current_status() {
        let shown = matching(&statuses(), "");

        assert_eq!(first_highlight(&shown, Some("shipped")), 3);
    }

    #[test]
    fn the_highlight_starts_on_the_first_status_when_the_current_one_is_not_shown() {
        let shown = matching(&statuses(), "");

        assert_eq!(first_highlight(&shown, Some("gone")), 0);
    }
}
