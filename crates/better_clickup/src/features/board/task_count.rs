//! How many Tasks a column of the Board view or a group of the List view holds: as many as the
//! Filter keeps, then "/total", muted, while it leaves some of them out.

use std::fmt;

use gpui_kit::component::h_flex;
use gpui_kit::{App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, rgb};

use crate::theme::palette::colors;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, IntoElement)]
pub struct TaskCount {
    /// How many Tasks the Filter keeps.
    kept: usize,
    /// How many Tasks there are, whatever the Filter.
    total: usize,
}

impl TaskCount {
    pub fn new(kept: usize, total: usize) -> Self {
        Self { kept, total }
    }

    /// Whether the Filter leaves out any of the Tasks.
    pub fn hides_some(self) -> bool {
        self.kept < self.total
    }
}

/// "kept/total" while the Filter leaves Tasks out, the count alone otherwise.
impl fmt::Display for TaskCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.hides_some() {
            write!(formatter, "{}/{}", self.kept, self.total)
        } else {
            write!(formatter, "{}", self.kept)
        }
    }
}

impl RenderOnce for TaskCount {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let total = self.hides_some().then(|| {
            div()
                .text_color(rgb(colors().muted))
                .child(format!("/{}", self.total))
        });
        h_flex().child(self.kept.to_string()).children(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_kept_out_of_total_while_the_filter_leaves_tasks_out() {
        assert_eq!(TaskCount::new(3, 12).to_string(), "3/12");
    }

    #[test]
    fn reads_the_count_alone_while_the_filter_leaves_none_out() {
        assert_eq!(TaskCount::new(12, 12).to_string(), "12");
    }
}
