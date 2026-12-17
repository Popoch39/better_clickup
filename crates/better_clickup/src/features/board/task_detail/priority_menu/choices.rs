//! What the priority menu offers: the four levels, from the most to the least urgent, then a way
//! to clear the priority, and those a query keeps.

use clickup::Priority;

use crate::features::board::task_parts::priority_label;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Level(Priority),
    Clear,
}

impl Choice {
    /// Every choice, in the order the menu lists them.
    pub const ALL: [Self; 5] = [
        Self::Level(Priority::Urgent),
        Self::Level(Priority::High),
        Self::Level(Priority::Normal),
        Self::Level(Priority::Low),
        Self::Clear,
    ];

    /// The priority the Task takes once this is picked.
    pub fn priority(self) -> Option<Priority> {
        match self {
            Self::Level(priority) => Some(priority),
            Self::Clear => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Level(priority) => priority_label(priority),
            Self::Clear => "Clear",
        }
    }

    /// The digit of its shortcut: 1 to 4 from the most urgent level, 0 to clear, as ClickUp
    /// has them.
    pub fn digit(self) -> u8 {
        match self {
            Self::Level(Priority::Urgent) => 1,
            Self::Level(Priority::High) => 2,
            Self::Level(Priority::Normal) => 3,
            Self::Level(Priority::Low) => 4,
            Self::Clear => 0,
        }
    }

    /// Whether this is what a Task of `current` priority has: a Task of none has the clear
    /// choice.
    pub fn is_current(self, current: Option<Priority>) -> bool {
        self.priority() == current
    }
}

/// The choices whose name holds `query`, whatever its case and the spaces around it: all of
/// them for an empty one.
pub fn matching(query: &str) -> Vec<Choice> {
    let query = query.trim().to_lowercase();
    Choice::ALL
        .into_iter()
        .filter(|choice| choice.label().to_lowercase().contains(&query))
        .collect()
}

/// Where the highlight starts among `shown`: on the choice of `current`, else on the first.
pub fn first_highlight(shown: &[Choice], current: Option<Priority>) -> usize {
    shown
        .iter()
        .position(|choice| choice.is_current(current))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_query_keeps_every_choice_in_order() {
        assert_eq!(matching("  "), Choice::ALL.to_vec());
    }

    #[test]
    fn a_query_keeps_the_choices_whose_name_holds_it_whatever_its_case() {
        assert_eq!(matching("UR"), vec![Choice::Level(Priority::Urgent)]);
    }

    #[test]
    fn a_query_that_names_nothing_keeps_nothing() {
        assert!(matching("zzz").is_empty());
    }

    #[test]
    fn the_highlight_starts_on_the_current_priority() {
        let shown = matching("");
        assert_eq!(first_highlight(&shown, Some(Priority::Normal)), 2);
    }

    #[test]
    fn the_highlight_starts_on_clear_for_a_task_of_no_priority() {
        let shown = matching("");
        assert_eq!(first_highlight(&shown, None), 4);
    }
}
