//! The quantities of a Task typed in the quantity popover, how each reads what is typed, and how
//! each shows.

use std::time::Duration;

use clickup::Task;

use crate::features::board::state::Board;
use crate::format::{duration_label, number_label, parse_duration, parse_points};

/// A quantity of a Task the user types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    /// How long the Task should take.
    Estimate,
    /// Its Sprint points.
    Points,
}

/// What a typed text sets the quantity to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Typed {
    /// Nothing typed: the quantity clears.
    Clear,
    Estimate(Duration),
    Points(f64),
    /// What was typed does not read.
    Invalid,
}

impl Quantity {
    /// The title over the field, in upper case.
    pub fn title(self) -> &'static str {
        match self {
            Self::Estimate => "TIME ESTIMATE",
            Self::Points => "SPRINT POINTS",
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Estimate => "2h 30m",
            Self::Points => "3",
        }
    }

    /// What can be typed, under the field.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Estimate => "Hours and minutes: 2h 30m, 90m, 1.5h",
            Self::Points => "A number: 1, 2, 3, 5, 8\u{2026}",
        }
    }

    /// That what was typed does not read, under the field.
    pub fn refusal(self) -> &'static str {
        match self {
            Self::Estimate => "Type a time, such as 2h 30m",
            Self::Points => "Type a number of zero or more",
        }
    }

    /// What a chip shows of a Task without this quantity.
    pub fn empty_label(self) -> &'static str {
        match self {
            Self::Estimate => "No estimate",
            Self::Points => "No points",
        }
    }

    /// The quantity of `task` as it shows, and as the field starts with; none while it has none.
    pub fn label(self, task: &Task) -> Option<String> {
        match self {
            Self::Estimate => task.time_estimate.map(duration_label),
            Self::Points => task.points.map(number_label),
        }
    }

    /// What `typed` sets the quantity to.
    pub fn read(self, typed: &str) -> Typed {
        if typed.trim().is_empty() {
            return Typed::Clear;
        }
        let read = match self {
            Self::Estimate => parse_duration(typed).map(Typed::Estimate),
            Self::Points => parse_points(typed).map(Typed::Points),
        };
        read.unwrap_or(Typed::Invalid)
    }

    /// Sets the quantity of the Task `task_id` of `board` to what `typed` reads as; nothing for
    /// a text that does not read.
    pub fn set(
        self,
        board: &mut Board,
        task_id: &str,
        typed: Typed,
        cx: &mut gpui_kit::Context<Board>,
    ) {
        match (self, typed) {
            (Self::Estimate, Typed::Clear) => board.set_time_estimate(task_id, None, cx),
            (Self::Estimate, Typed::Estimate(estimate)) => {
                board.set_time_estimate(task_id, Some(estimate), cx);
            }
            (Self::Points, Typed::Clear) => board.set_points(task_id, None, cx),
            (Self::Points, Typed::Points(points)) => board.set_points(task_id, Some(points), cx),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_typed_clears() {
        assert_eq!(Quantity::Points.read("  "), Typed::Clear);
    }

    #[test]
    fn an_estimate_reads_hours_and_minutes() {
        assert_eq!(
            Quantity::Estimate.read("1h 15m"),
            Typed::Estimate(Duration::from_secs(4_500))
        );
    }

    #[test]
    fn points_read_a_number() {
        assert_eq!(Quantity::Points.read("5"), Typed::Points(5.));
    }

    #[test]
    fn text_that_does_not_read_is_refused() {
        assert_eq!(
            [
                Quantity::Estimate.read("soon"),
                Quantity::Points.read("lots")
            ],
            [Typed::Invalid; 2]
        );
    }
}
