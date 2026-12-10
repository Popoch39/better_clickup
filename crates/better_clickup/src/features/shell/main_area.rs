//! The main area of the shell: an invitation to pick a List until one is open, then the Board
//! view of the open List.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, Div, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, px,
};

use crate::components::EmptyState;
use crate::features::board::BoardView;
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::rise_in;

pub(super) fn main_area(board_view: Option<&Entity<BoardView>>, cx: &App) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(SHELL_GAP))
        .child(view(board_view, cx))
}

/// The view of the main area. Each one rises in as it replaces the last, a List as another.
fn view(board_view: Option<&Entity<BoardView>>, cx: &App) -> AnyElement {
    match board_view {
        None => rise_in(
            v_flex().flex_1().child(EmptyState::new(
                IconName::List,
                "Pick a List",
                "Choose a List in the sidebar to open it here.",
            )),
            "pick-a-list",
        )
        .into_any_element(),
        Some(board_view) => rise_in(
            v_flex().flex_1().min_h_0().child(board_view.clone()),
            SharedString::from(format!("list-{}", board_view.read(cx).list_id())),
        )
        .into_any_element(),
    }
}
