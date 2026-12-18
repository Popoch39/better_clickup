//! How a row of the sidebar marks its Folder or its List as a Favorite, or takes it out of them:
//! the item of its context menu, and the star it shows under the pointer as a shortcut.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    App, Entity, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

use crate::components::HoverSurface;
use crate::favorites::{Favorite, Favorites};
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::palette::colors;

/// The square of the star of a row, and the star in it.
const STAR_BUTTON_SIDE: f32 = 20.;
const STAR_SIZE: f32 = 14.;

/// The Favorites of the Workspace the sidebar shows, which its rows read and change.
#[derive(Clone)]
pub(super) struct WorkspaceFavorites {
    favorites: Entity<Favorites>,
    workspace_id: SharedString,
}

impl WorkspaceFavorites {
    pub(super) fn new(favorites: &Entity<Favorites>, workspace_id: &str) -> Self {
        Self {
            favorites: favorites.clone(),
            workspace_id: SharedString::from(workspace_id.to_owned()),
        }
    }

    pub(super) fn favorites(&self) -> &Entity<Favorites> {
        &self.favorites
    }

    /// Whether the Folder or the List `id` is a Favorite of the Workspace.
    pub(super) fn contains(&self, id: &str, cx: &App) -> bool {
        self.favorites.read(cx).contains(&self.workspace_id, id)
    }

    /// Marks `favorite` as a Favorite of the Workspace, or takes it out of them.
    fn toggle(&self, favorite: Favorite, cx: &mut App) {
        let workspace_id = self.workspace_id.clone();
        self.favorites.update(cx, |favorites, cx| {
            favorites.toggle(&workspace_id, favorite, cx);
        });
    }
}

/// What the star of a row does, and how it shows.
struct StarLook {
    icon: IconName,
    label: &'static str,
}

/// The star the row `row_id` shows under the pointer: hollow, in `rest_color`, while
/// `favorite` is not a Favorite, which a click makes it; filled in the accent once it is one,
/// which a click takes it out of the Favorites. A press on it is not a press on its row.
pub(super) fn star_button(
    row_id: &str,
    favorite: &Favorite,
    favorites: &WorkspaceFavorites,
    rest_color: Hsla,
    cx: &App,
) -> impl IntoElement + use<> {
    let marked = favorites.contains(favorite.id(), cx);
    let (look, color) = if marked {
        (
            StarLook {
                icon: IconName::StarFill,
                label: "Remove from Favorites",
            },
            rgb(colors().accent).into(),
        )
    } else {
        (
            StarLook {
                icon: IconName::Star,
                label: "Add to Favorites",
            },
            rest_color,
        )
    };
    toggle_button(row_id, look, color, favorite, favorites)
}

/// The button a row of the Favorites section shows under the pointer, which takes its Folder or
/// its List out of the Favorites.
pub(super) fn remove_button(
    row_id: &str,
    favorite: &Favorite,
    favorites: &WorkspaceFavorites,
) -> impl IntoElement + use<> {
    let look = StarLook {
        icon: IconName::StarOff,
        label: "Remove from Favorites",
    };
    let color = rgb(colors().muted).into();
    toggle_button(row_id, look, color, favorite, favorites)
}

fn toggle_button(
    row_id: &str,
    look: StarLook,
    color: Hsla,
    favorite: &Favorite,
    favorites: &WorkspaceFavorites,
) -> impl IntoElement + use<> {
    let (favorite, favorites) = (favorite.clone(), favorites.clone());
    let label = look.label;
    let button = HoverSurface::new(
        SharedString::from(format!("{row_id}-favorite")),
        px(RADIUS_SMALL),
    )
    .foreground(color)
    .flex()
    .items_center()
    .justify_center()
    .size(px(STAR_BUTTON_SIDE))
    .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
    .on_click(move |_, _, cx| {
        // The row under it opens its Folder or its List: the star only marks it.
        cx.stop_propagation();
        favorites.toggle(favorite.clone(), cx);
    })
    .child(Icon::new(look.icon).size(px(STAR_SIZE)));
    div()
        .flex_none()
        // A press on the star is not a press on its row, whose fill would draw in.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
}

/// The item of the context menu of a row that marks `favorite` as a Favorite, or takes it out
/// of them when it is one.
pub(super) fn favorite_menu(
    menu: PopupMenu,
    favorite: &Favorite,
    favorites: &WorkspaceFavorites,
    cx: &App,
) -> PopupMenu {
    let (label, icon) = if favorites.contains(favorite.id(), cx) {
        ("Remove from Favorites", IconName::StarOff)
    } else {
        ("Add to Favorites", IconName::Star)
    };
    let kind = match favorite {
        Favorite::Folder(_) => "Folder",
        Favorite::List(_) => "List",
    };
    let (favorite, favorites) = (favorite.clone(), favorites.clone());
    menu.accessibility_label(kind).item(
        PopupMenuItem::new(label)
            .icon(icon)
            .on_click(move |_, _, cx| favorites.toggle(favorite.clone(), cx)),
    )
}
