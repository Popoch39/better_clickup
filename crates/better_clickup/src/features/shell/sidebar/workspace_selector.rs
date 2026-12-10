//! The top of the sidebar: the Workspace shown, which opens a menu of every Workspace of the
//! Authorized User to show another one.

use clickup::Workspace;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{
    App, Div, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::components::HoverSurface;
use crate::format::initial;
use crate::session::Session;
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::palette::{INK, SURFACE};
use crate::theme::typography::Typography as _;

const HEIGHT: f32 = 40.;
const NAME_SIZE: f32 = 14.;
const MARK_SIDE: f32 = 26.;
const MARK_RADIUS: f32 = 8.;
const MARK_INITIAL_SIZE: f32 = 13.;
const CHEVRON_SIZE: f32 = 16.;
/// The menu is at least as wide as the selector, in the sidebar.
const MENU_MIN_WIDTH: f32 = 238.;

#[derive(IntoElement)]
pub(super) struct WorkspaceSelector {
    session: Entity<Session>,
    shown: Workspace,
    /// Every Workspace, by identifier and name, in the order ClickUp returns them.
    workspaces: Vec<(String, SharedString)>,
}

impl WorkspaceSelector {
    pub(super) fn new(
        session: &Entity<Session>,
        shown: &Workspace,
        workspaces: impl IntoIterator<Item = Workspace>,
    ) -> Self {
        Self {
            session: session.clone(),
            shown: shown.clone(),
            workspaces: workspaces
                .into_iter()
                .map(|workspace| (workspace.id, workspace.name.into()))
                .collect(),
        }
    }
}

impl RenderOnce for WorkspaceSelector {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            session,
            shown,
            workspaces,
        } = self;
        let shown_id = shown.id.clone();
        HoverSurface::new("workspace-selector", px(RADIUS_CONTROL))
            .foreground(rgb(INK))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(HEIGHT))
            .px(px(8.))
            .child(workspace_mark(&shown.name))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(NAME_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(shown.name),
            )
            .child(Icon::new(IconName::ChevronDown).size(px(CHEVRON_SIZE)))
            .dropdown_menu(move |menu, _, _| workspace_menu(menu, &session, &workspaces, &shown_id))
    }
}

/// One item per Workspace, the shown one checked. Picking one shows it.
fn workspace_menu(
    menu: PopupMenu,
    session: &Entity<Session>,
    workspaces: &[(String, SharedString)],
    shown_id: &str,
) -> PopupMenu {
    workspaces
        .iter()
        .fold(menu.min_w(px(MENU_MIN_WIDTH)), |menu, (id, name)| {
            let session = session.clone();
            let id = id.clone();
            menu.item(
                PopupMenuItem::new(name.clone())
                    .checked(id == shown_id)
                    .on_click(move |_, _, cx| {
                        session.update(cx, |session, cx| session.select_workspace(&id, cx));
                    }),
            )
        })
}

/// The initial of the Workspace on an ink square.
fn workspace_mark(name: &str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MARK_SIDE))
        .rounded(px(MARK_RADIUS))
        .bg(rgb(INK))
        .text_color(rgb(SURFACE))
        .display_font()
        .font_weight(FontWeight::BOLD)
        .text_size(px(MARK_INITIAL_SIZE))
        .child(initial(name))
}
