//! The assignees of a Task as its card shows them: their avatars, or an empty seat.

use clickup::User;
use gpui_kit::{AnyElement, IntoElement, px};

use super::unassigned_mark::unassigned_mark;
use crate::components::AvatarStack;

const AVATAR_SIDE: f32 = 24.;
/// How many assignees a card shows before it counts the others.
const MAX_AVATARS: usize = 3;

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
