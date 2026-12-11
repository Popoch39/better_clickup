//! The main area of the shell: the page the rail shows. On the Spaces, an invitation to pick a
//! List until a page is open, then the Board view of the open List or the Folder page of the
//! open Folder; else the Preferences.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Div, Entity, IntoElement, ParentElement as _, Styled as _, px};

use super::page::Page;
use crate::components::EmptyState;
use crate::features::PreferencesView;
use crate::features::board::BoardView;
use crate::features::folder::FolderPage;
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::{fade_in, rise_in};

/// What the main area shows: the `page`, from the `board_view` of the open List, the
/// `folder_page` of the open Folder or the `preferences`.
pub(super) struct MainArea<'a> {
    pub(super) page: Page,
    pub(super) board_view: Option<&'a Entity<BoardView>>,
    pub(super) folder_page: Option<&'a Entity<FolderPage>>,
    pub(super) preferences: &'a Entity<PreferencesView>,
}

pub(super) fn main_area(area: MainArea<'_>) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(SHELL_GAP))
        .child(view(area))
}

/// The view of the main area. A page rises in as it replaces the last, each Folder with a Folder
/// page of its own; a List fades in where the last one stood, so that its header and its board do
/// not drop and rise again: each List has a Board view of its own, laid out like the last. Cached,
/// so that a frame of the navigation or of the Command palette does not draw the board or the
/// page again.
fn view(area: MainArea<'_>) -> AnyElement {
    match (area.page, area.board_view, area.folder_page) {
        (Page::Preferences, _, _) => rise_in(
            v_flex()
                .flex_1()
                .min_h_0()
                .child(area.preferences.clone().cached(PreferencesView::layout())),
            "preferences",
        )
        .into_any_element(),
        (Page::Spaces, None, None) => rise_in(
            v_flex().flex_1().child(EmptyState::new(
                IconName::List,
                "Pick a List",
                "Choose a List in the sidebar to open it here.",
            )),
            "pick-a-list",
        )
        .into_any_element(),
        (Page::Spaces, Some(board_view), _) => fade_in(
            v_flex()
                .flex_1()
                .min_h_0()
                .child(board_view.clone().cached(BoardView::layout())),
            ("list", board_view.entity_id()),
        )
        .into_any_element(),
        (Page::Spaces, None, Some(folder_page)) => rise_in(
            v_flex()
                .flex_1()
                .min_h_0()
                .child(folder_page.clone().cached(FolderPage::layout())),
            ("folder", folder_page.entity_id()),
        )
        .into_any_element(),
    }
}
