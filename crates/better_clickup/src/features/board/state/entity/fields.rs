//! The properties of the open Task beyond its Status, priority, dates and assignees: its time
//! estimate, Sprint points and tags, which change like the others (see `editing.rs`), the tags
//! of its Space to pick from, and whether its empty properties hide.

use std::sync::Arc;
use std::time::Duration;

use clickup::{Error, Tag};
use gpui_kit::Context;

use super::Board;
use crate::features::board::state::space_tags::SpaceTags;
use crate::features::board::task_edit::{TaskChange, has_tag};
use crate::services::RuntimeBridge;

impl Board {
    /// Sets how long the Task `task_id` should take, or clears the estimate with none.
    pub fn set_time_estimate(
        &mut self,
        task_id: &str,
        estimate: Option<Duration>,
        cx: &mut Context<Self>,
    ) {
        self.edit_task(task_id, TaskChange::TimeEstimate(estimate), cx);
    }

    /// Sets the Sprint points of the Task `task_id`, or clears them with none.
    pub fn set_points(&mut self, task_id: &str, points: Option<f64>, cx: &mut Context<Self>) {
        self.edit_task(task_id, TaskChange::Points(points), cx);
    }

    /// Gives the Task `task_id` `tag`, or takes it off when it has it.
    pub fn toggle_tag(&mut self, task_id: &str, tag: &Tag, cx: &mut Context<Self>) {
        let tagged = self
            .task(task_id)
            .is_some_and(|task| has_tag(task, &tag.name));
        let change = if tagged {
            TaskChange::RemoveTag(tag.name.clone())
        } else {
            TaskChange::AddTag(tag.clone())
        };
        self.edit_task(task_id, change, cx);
    }

    /// The tags of the Space `space_id`, as far as they are loaded; none before they are asked
    /// for, or while the tags of another Space are.
    pub fn space_tags(&self, space_id: &str) -> Option<&SpaceTags> {
        self.space_tags
            .as_ref()
            .filter(|tags| tags.space_id() == space_id)
    }

    /// Loads the tags of the Space `space_id`, unless they are loaded or loading.
    pub fn load_space_tags(&mut self, space_id: &str, cx: &mut Context<Self>) {
        if matches!(
            self.space_tags(space_id),
            Some(SpaceTags::Loading { .. } | SpaceTags::Loaded { .. })
        ) {
            return;
        }
        self.space_tags = Some(SpaceTags::Loading {
            space_id: space_id.to_owned(),
        });
        let client = Arc::clone(&self.client);
        let loaded_id = space_id.to_owned();
        let space_id = space_id.to_owned();
        self.space_tags_load = Some(RuntimeBridge::load(
            async move { client.space_tags(&loaded_id).await },
            move |board: &mut Self, result, cx| board.finish_space_tags(space_id, result, cx),
            cx,
        ));
        cx.notify();
    }

    pub(in crate::features::board::state) fn finish_space_tags(
        &mut self,
        space_id: String,
        result: Result<Vec<Tag>, Error>,
        cx: &mut Context<Self>,
    ) {
        self.space_tags = Some(match result {
            Ok(tags) => SpaceTags::Loaded { space_id, tags },
            Err(error) => {
                Self::take_in_failure(&error, cx);
                SpaceTags::Failed { space_id }
            }
        });
        self.space_tags_load = None;
        cx.notify();
    }

    /// Whether the properties of the open Task hide those that are empty.
    pub fn hides_empty_fields(&self) -> bool {
        self.hides_empty_fields
    }

    /// Hides the empty properties of the open Task when `hides`, shows them again otherwise.
    pub fn set_hides_empty_fields(&mut self, hides: bool, cx: &mut Context<Self>) {
        if self.hides_empty_fields != hides {
            self.hides_empty_fields = hides;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use clickup::BoardContent;
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;

    fn board(cx: &mut TestAppContext) -> Entity<Board> {
        let content = BoardContent {
            statuses: vec![status("to do")],
            tasks: vec![task("a", "to do", 0.)],
        };
        loaded_board(cx, content)
    }

    #[test]
    fn a_new_estimate_shows_at_once() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let estimate = Some(Duration::from_secs(5_400));

        board.update(&mut cx, |board, cx| {
            board.set_time_estimate("a", estimate, cx)
        });

        let shown = board.read_with(&cx, |board, _| {
            board.task("a").and_then(|task| task.time_estimate)
        });
        assert_eq!(shown, estimate);
    }

    #[test]
    fn toggling_a_tag_gives_it_then_takes_it_off() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);
        let tags = |board: &Entity<Board>, cx: &TestAppContext| {
            board.read_with(cx, |board, _| {
                board
                    .task("a")
                    .map(|task| task.tags.clone())
                    .unwrap_or_default()
            })
        };
        let bug = Tag {
            name: "bug".to_owned(),
            foreground: None,
            background: Some("#e03131".to_owned()),
        };

        board.update(&mut cx, |board, cx| board.toggle_tag("a", &bug, cx));
        assert_eq!(tags(&board, &cx), std::slice::from_ref(&bug));

        board.update(&mut cx, |board, cx| board.toggle_tag("a", &bug, cx));
        assert!(tags(&board, &cx).is_empty());
    }

    #[test]
    fn the_tags_of_another_space_are_not_those_of_this_one() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.load_space_tags("1", cx));

        let (this, other) = board.read_with(&cx, |board, _| {
            (
                board.space_tags("1").is_some(),
                board.space_tags("2").is_some(),
            )
        });
        assert!(this && !other);
    }

    #[test]
    fn the_empty_fields_show_until_hidden() {
        let mut cx = TestAppContext::single();
        let board = board(&mut cx);

        board.update(&mut cx, |board, cx| board.set_hides_empty_fields(true, cx));

        assert!(board.read_with(&cx, |board, _| board.hides_empty_fields()));
    }
}
