//! The sidebar of the shell: the Workspace selector, the Search row, then the Spaces of the
//! Workspace shown.

use clickup::WorkspaceOverview;
use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, rgb,
};

use super::favorite_toggle::WorkspaceFavorites;
use super::favorites_section::favorites_section;
use super::reveal::{RevealMark, SidebarScroll};
use super::search_row::SearchRow;
use super::space_tree::{section_title, space_skeleton, spaces_section};
use super::workspace_selector::WorkspaceSelector;
use crate::components::{Button, ButtonKind, Skeleton};
use crate::favorites::Favorites;
use crate::format::failure_message;
use crate::session::{Overview, Selection, Session, SessionState};
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The widths of the skeleton Space names, varied so they read as names rather than as a grid.
const SKELETON_SPACE_WIDTHS: [f32; 4] = [144., 96., 176., 120.];

#[derive(IntoElement)]
pub struct Sidebar {
    session: Entity<Session>,
    /// The Favorites of every Workspace, which the sidebar shows those of the one shown of.
    favorites: Entity<Favorites>,
    /// The scroll the view that holds the sidebar keeps for it, and the row being revealed.
    reveal: RevealMark,
}

impl Sidebar {
    pub fn new(
        session: &Entity<Session>,
        favorites: &Entity<Favorites>,
        scroll: &SidebarScroll,
    ) -> Self {
        Self {
            session: session.clone(),
            favorites: favorites.clone(),
            reveal: scroll.mark(),
        }
    }

    /// What the sidebar holds for the overview as it stands. Each state fades in over the last,
    /// such as the Spaces over their skeleton, or the Spaces of another Workspace.
    fn body(&self, overview: &Overview, selection: &Selection, cx: &App) -> AnyElement {
        match overview {
            Overview::Loading => fade_in(skeleton(), "sidebar-loading").into_any_element(),
            Overview::Failed(error) => {
                fade_in(self.failure(failure_message(error)), "sidebar-failed").into_any_element()
            }
            Overview::Loaded(workspaces) => match self.session.read(cx).shown_workspace() {
                None => fade_in(no_workspace(), "sidebar-empty").into_any_element(),
                Some(shown) => {
                    let id = format!("sidebar-workspace-{}", shown.workspace.id);
                    fade_in(self.workspace(shown, workspaces, selection, cx), id).into_any_element()
                }
            },
        }
    }

    /// The Workspace shown, under the selector that switches to the others and the Search row:
    /// its Favorites, then its Spaces.
    fn workspace(
        &self,
        shown: &WorkspaceOverview,
        workspaces: &[WorkspaceOverview],
        selection: &Selection,
        cx: &App,
    ) -> Div {
        let selector = WorkspaceSelector::new(
            &self.session,
            &shown.workspace,
            workspaces.iter().map(|entry| entry.workspace.clone()),
        );
        let favorites = WorkspaceFavorites::new(&self.favorites, &shown.workspace.id);
        content()
            .child(selector)
            .child(SearchRow)
            .children(favorites_section(&self.session, &favorites, selection, cx))
            .child(spaces_section(
                &self.session,
                shown,
                selection,
                &self.reveal,
                &favorites,
                cx,
            ))
    }

    /// Why the Workspaces could not be listed, and a way to try again.
    fn failure(&self, message: SharedString) -> Div {
        let session = self.session.clone();
        let retry = Button::new("retry-overview", ButtonKind::Ghost, "Try again")
            .on_click(move |_, _, cx| session.update(cx, |session, cx| session.reload(cx)));
        content()
            .gap(px(8.))
            .px(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Could not load your Workspaces"),
            )
            .child(
                div()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(rgb(colors().danger))
                    .child(message),
            )
            .child(retry)
    }
}

impl RenderOnce for Sidebar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let body = match self.session.read(cx).state() {
            SessionState::SignedIn {
                overview,
                selection,
                ..
            } => Some(self.body(overview, selection, cx)),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        };
        div()
            .id("sidebar")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(self.reveal.scroll_handle())
            .py(px(12.))
            .px(px(10.))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .text_color(rgb(colors().text_strong))
            .children(body)
    }
}

/// The column the sections of the sidebar stack in.
fn content() -> Div {
    v_flex().gap(px(14.))
}

/// Stands where the Workspace selector and the Spaces will, laid out like them, while they load.
/// The Search row is there already: the Command palette opens over a Session that still loads.
fn skeleton() -> Div {
    let selector = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(40.))
        .px(px(8.))
        .child(Skeleton::new().size(px(26.)))
        .child(Skeleton::new().w(px(128.)).h(px(14.)));
    let spaces = v_flex()
        .gap(px(2.))
        .child(section_title("SPACES"))
        .children(SKELETON_SPACE_WIDTHS.map(space_skeleton));
    content().child(selector).child(SearchRow).child(spaces)
}

fn no_workspace() -> Div {
    content().px(px(8.)).child(
        div()
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(colors().muted))
            .child("You do not belong to any Workspace."),
    )
}
