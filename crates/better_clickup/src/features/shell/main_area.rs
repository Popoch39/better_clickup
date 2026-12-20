//! The main area of the shell: the page the rail shows. Home; on the Spaces, an invitation to
//! pick a List until a page is open, then the Board view of the open List or the Folder page of
//! the open Folder; else the Inbox or the Preferences.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, Div, Entity, IntoElement, ParentElement as _, Styled as _, px};

use super::page::Page;
use crate::components::EmptyState;
use crate::features::board::BoardView;
use crate::features::folder::FolderPage;
use crate::features::home::HomePage;
use crate::features::{InboxPage, PreferencesView};
use crate::theme::metrics::SHELL_GAP;
use crate::theme::motion::{rise_in, veil_out};

/// What the main area shows: the `page`, from `home`, the `board_view` of the open List, the
/// `folder_page` of the open Folder, the `inbox` or the `preferences`.
pub(super) struct MainArea<'a> {
    pub(super) page: Page,
    pub(super) home: &'a Entity<HomePage>,
    pub(super) board_view: Option<&'a Entity<BoardView>>,
    pub(super) folder_page: Option<&'a Entity<FolderPage>>,
    pub(super) inbox: &'a Entity<InboxPage>,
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
/// not drop and rise again: each List has a Board view of its own, laid out like the last.
///
/// Home is not cached either, for the same reason as the Folder page: each of its cards is a
/// cached view, and rises in itself, so that no fade lies over a cached view.
///
/// The Inbox and the Preferences are cached: a frame of the navigation or of the Command palette does not draw
/// them again. The Board view and the Folder page are not: gpui draws again every cached view
/// inside a cached view it draws again, and the frame of any column or tile marks the page that
/// holds it, so a cached page would draw all its columns or tiles on the frame of one. They stay
/// light and draw again with the shell, and reuse their cached columns, drawer and tiles.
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
        (Page::Home, _, _) => v_flex()
            .flex_1()
            .min_h_0()
            .child(area.home.clone())
            .into_any_element(),
        (Page::Inbox, _, _) => rise_in(
            v_flex()
                .flex_1()
                .min_h_0()
                .child(area.inbox.clone().cached(InboxPage::layout())),
            "inbox",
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
        // Under a veil rather than faded itself: the columns keep their opacity, and their cache.
        (Page::Spaces, Some(board_view), _) => v_flex()
            .relative()
            .flex_1()
            .min_h_0()
            .child(board_view.clone())
            .child(veil_out(("list", board_view.entity_id())))
            .into_any_element(),
        (Page::Spaces, None, Some(folder_page)) => rise_in(
            v_flex().flex_1().min_h_0().child(folder_page.clone()),
            ("folder", folder_page.entity_id()),
        )
        .into_any_element(),
    }
}
