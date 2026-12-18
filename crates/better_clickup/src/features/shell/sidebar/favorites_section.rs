//! The Favorites section of the sidebar, over the Spaces: a row per Favorite of the Workspace
//! shown, its star in the accent while its page is the one open. Clicking a row opens its List,
//! or the Folder page of its Folder. A Favorite marked or taken out grows or folds the section.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{
    AnyElement, App, ClickEvent, Entity, Hsla, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px, rgb,
};

use super::favorite_toggle::{WorkspaceFavorites, favorite_menu, remove_button};
use super::space_content::{folding, row_stack};
use super::space_tree::{ROW_HEIGHT, section_title};
use crate::components::HoverSurface;
use crate::favorites::{Favorite, shown_favorites};
use crate::session::{Selection, Session};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;

/// The left padding of a row, which its star starts at, as that of a Space.
const ROW_PADDING: f32 = 8.;
const STAR_SIZE: f32 = 15.;

/// The Favorites section; none while the Workspace shown has no Favorite.
pub(super) fn favorites_section(
    session: &Entity<Session>,
    favorites: &WorkspaceFavorites,
    selection: &Selection,
    cx: &App,
) -> Option<impl IntoElement> {
    let shown = shown_favorites(favorites.favorites().read(cx), session.read(cx));
    if shown.is_empty() {
        return None;
    }
    let rows: Vec<AnyElement> = shown
        .iter()
        .map(|favorite| favorite_row(session, favorite, favorites, selection))
        .collect();
    let count = rows.len();
    let section = v_flex().child(section_title("FAVORITES")).child(folding(
        "favorite-rows".to_owned(),
        row_stack(rows),
        count,
        true,
    ));
    Some(fade_in(section, "favorites-section"))
}

/// A Favorite: its star, in the accent while its page is open, and its name. Under the pointer it
/// shows the button that takes it out of the Favorites, as its context menu does.
fn favorite_row(
    session: &Entity<Session>,
    favorite: &Favorite,
    favorites: &WorkspaceFavorites,
    selection: &Selection,
) -> AnyElement {
    let id = format!("favorite-{}", favorite.id());
    let star_color: Hsla = if is_open(favorite, selection) {
        rgb(colors().accent).into()
    } else {
        rgb(colors().muted).into()
    };
    let (menu_favorite, menu_favorites) = (favorite.clone(), favorites.clone());
    let row = HoverSurface::new(SharedString::from(id.clone()), px(RADIUS_ROW))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .on_click(open(session, favorite))
        .child(
            Icon::new(IconName::Star)
                .size(px(STAR_SIZE))
                .text_color(star_color),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(favorite.name().to_owned()),
        )
        .revealed(remove_button(&id, favorite, favorites))
        .context_menu(move |menu, _, cx| favorite_menu(menu, &menu_favorite, &menu_favorites, cx));
    // Fades in as it is marked, while the section grows to it.
    fade_in(div().child(row), SharedString::from(format!("{id}-in"))).into_any_element()
}

/// Whether the page of `favorite` is the one the main area opens.
fn is_open(favorite: &Favorite, selection: &Selection) -> bool {
    match favorite {
        Favorite::List(favorite) => selection
            .selected_list()
            .is_some_and(|selected| selected.list.id == favorite.list.id),
        Favorite::Folder(folder) => selection
            .selected_folder()
            .is_some_and(|selected| selected.folder.id == folder.id),
    }
}

/// What clicking the row of `favorite` does: open its List, or the Folder page of its Folder.
fn open(
    session: &Entity<Session>,
    favorite: &Favorite,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (session, favorite) = (session.clone(), favorite.clone());
    move |_, _, cx| {
        session.update(cx, |session, cx| match &favorite {
            Favorite::List(favorite) => session.select_list(favorite.selected(), cx),
            Favorite::Folder(folder) => session.open_folder(&folder.space_id, &folder.id, cx),
        });
    }
}
