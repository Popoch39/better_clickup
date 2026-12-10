//! The main area of the shell: an invitation to pick a List until one is open, then the open
//! List.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Div, IntoElement, ParentElement as _, SharedString, Styled as _, px};

use crate::components::EmptyState;
use crate::features::board::ListHeader;
use crate::session::SelectedList;
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::rise_in;

pub(super) fn main_area(selected: Option<&SelectedList>) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(SHELL_GAP))
        .gap(px(SHELL_GAP))
        .child(view(selected))
}

/// The view of the main area. Each one rises in as it replaces the last, a List as another.
fn view(selected: Option<&SelectedList>) -> AnyElement {
    match selected {
        None => rise_in(
            v_flex().flex_1().child(EmptyState::new(
                IconName::List,
                "Pick a List",
                "Choose a List in the sidebar to open it here.",
            )),
            "pick-a-list",
        )
        .into_any_element(),
        Some(selected) => rise_in(
            v_flex().child(ListHeader::new(selected)),
            SharedString::from(format!("list-{}", selected.list.id)),
        )
        .into_any_element(),
    }
}
