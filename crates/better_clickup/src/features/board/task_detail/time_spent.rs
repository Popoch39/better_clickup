//! The time tracked on the Task the drawer or the sheet shows, and the time left of its
//! estimate, read only: they change as time is tracked in ClickUp.

use std::time::Duration;

use clickup::Task;
use gpui_kit::{AnyElement, IntoElement as _, ParentElement as _, Styled as _, div, rgb};

use crate::format::duration_label;
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

/// How much of its estimate a Task has left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remaining {
    /// This much time is left.
    Left(Duration),
    /// The time tracked went past the estimate by this much.
    Over(Duration),
}

impl Remaining {
    /// What `task` has left of its estimate; none for a Task without one.
    pub fn of(task: &Task) -> Option<Self> {
        let estimate = task.time_estimate?;
        let spent = task.time_spent.unwrap_or_default();
        Some(match estimate.checked_sub(spent) {
            Some(left) => Self::Left(left),
            None => Self::Over(spent - estimate),
        })
    }
}

/// The time tracked on `task`, or that none was.
pub fn tracked_value(task: &Task) -> AnyElement {
    match task.time_spent {
        Some(spent) => data_value(duration_label(spent), colors().ink),
        None => empty_value(),
    }
}

/// The time `task` has left of its estimate, in the colour of an overdue Task once the time
/// tracked went past it, or that it has no estimate.
pub fn remaining_value(task: &Task) -> AnyElement {
    match Remaining::of(task) {
        Some(Remaining::Left(left)) => data_value(duration_label(left), colors().ink),
        Some(Remaining::Over(over)) => data_value(
            format!("{} over", duration_label(over)),
            colors().overdue_text,
        ),
        None => empty_value(),
    }
}

/// A value that cannot be changed here, laid as the text of a chip so that it lines up with
/// the chips of the other properties.
pub fn read_only(value: impl gpui_kit::IntoElement) -> gpui_kit::Div {
    div()
        .pl(gpui_kit::px(READ_ONLY_INSET))
        .min_w_0()
        .child(value)
}

/// That a property has no value.
pub fn empty_value() -> AnyElement {
    read_only(div().text_color(rgb(colors().muted)).child("Empty")).into_any_element()
}

/// How far a read-only value sits in from the start of its cell: as far as the text of a chip,
/// past its edge and its padding.
const READ_ONLY_INSET: f32 = 11.;

fn data_value(text: String, color: u32) -> AnyElement {
    read_only(div().data_font().text_color(rgb(color)).child(text)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::task;

    fn hours(hours: u64) -> Duration {
        Duration::from_secs(hours * 3_600)
    }

    fn timed(estimate: Option<u64>, spent: Option<u64>) -> Task {
        let mut task = task("a", "to do", 0.);
        task.time_estimate = estimate.map(hours);
        task.time_spent = spent.map(hours);
        task
    }

    #[test]
    fn a_task_without_estimate_has_nothing_left() {
        assert_eq!(Remaining::of(&timed(None, Some(2))), None);
    }

    #[test]
    fn what_is_left_is_the_estimate_less_the_time_tracked() {
        assert_eq!(
            Remaining::of(&timed(Some(5), Some(2))),
            Some(Remaining::Left(hours(3)))
        );
    }

    #[test]
    fn a_task_with_no_time_tracked_has_its_whole_estimate_left() {
        assert_eq!(
            Remaining::of(&timed(Some(5), None)),
            Some(Remaining::Left(hours(5)))
        );
    }

    #[test]
    fn time_tracked_past_the_estimate_is_over() {
        assert_eq!(
            Remaining::of(&timed(Some(2), Some(3))),
            Some(Remaining::Over(hours(1)))
        );
    }
}
