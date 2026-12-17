//! The bottom row of a card: the tags and the due date of its Task, then its assignees.

use clickup::User;
use gpui_kit::component::h_flex;
use gpui_kit::{AnyElement, Div, IntoElement, ParentElement as _, SharedString, Styled as _, px};

use super::due_pill::due_pill;
use super::tag_pill::tag_pill;
use super::unassigned_mark::unassigned_mark;
use crate::components::AvatarStack;
use crate::features::board::due_date::DueDate;

const AVATAR_SIDE: f32 = 24.;
/// How many assignees a card shows before it counts the others.
const MAX_AVATARS: usize = 3;

/// The tags and the due date, wrapping when they do not fit, then `assignees` at the right end:
/// [`assignee_marks`], or what opens the assignee menu.
pub fn meta_row(tags: &[SharedString], due: Option<&DueDate>, assignees: impl IntoElement) -> Div {
    let labels = h_flex()
        .flex_1()
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .children(tags.iter().map(|tag| tag_pill(tag)))
        .children(due.map(due_pill));
    h_flex()
        .items_center()
        .gap(px(6.))
        .child(labels)
        .child(assignees)
}

/// The first assignees and how many more, or a dashed circle when nobody is assigned.
pub fn assignee_marks(assignees: &[User]) -> AnyElement {
    if assignees.is_empty() {
        unassigned_mark().into_any_element()
    } else {
        AvatarStack::new(assignees, px(AVATAR_SIDE))
            .limit(MAX_AVATARS)
            .into_any_element()
    }
}
