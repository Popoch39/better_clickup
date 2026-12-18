//! The content of a Space, folding open under its row: its Folders, then its folderless Lists.
//! Clicking a Folder opens its Folder page and expands it: its Lists fold open under it, indented
//! once more; its chevron alone expands or collapses it. Clicking a List opens it.
//!
//! Every row has the same height, so the height of what folds open is known before it is laid
//! out, and it can grow to it and fold back with a spring.

use clickup::{Folder, List, Space, SpaceContent};
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString, SpringAnimation,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};

use super::favorite_toggle::{WorkspaceFavorites, favorite_menu, star_button};
use super::reveal::RevealMark;
use super::space_tree::{ROW_GAP, ROW_HEIGHT, chevron};
use crate::components::{HoverSurface, LazyBlock, Skeleton, status_dot};
use crate::favorites::{Favorite, FavoriteFolder, FavoriteList};
use crate::format::space_content_failure_message;
use crate::session::{SelectedList, Selection, Session, SessionState, SpaceContentState};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{self, fade_in};
use crate::theme::palette::{clickup_color, colors};

/// Where the rows of the content start, from the left edge of the tree: a Folder under its
/// Space, a List under its Folder, a List in no Folder under its Space.
const FOLDER_PADDING: f32 = 22.;
const LIST_IN_FOLDER_PADDING: f32 = 46.;
const FOLDERLESS_LIST_PADDING: f32 = 36.;
/// The right padding of a row, a little wider on the selected List.
const ROW_END_PADDING: f32 = 8.;
const SELECTED_ROW_END_PADDING: f32 = 10.;
const FOLDER_ICON_SIZE: f32 = 16.;
/// The room the colour mark of a List takes before its name, inside its padding: the names of
/// the Lists line up whether ClickUp gives them a colour or not.
const LIST_MARK_GUTTER: f32 = 14.;
/// The square the chevron of a Folder takes clicks in.
const FOLDER_TOGGLE_SIDE: f32 = 20.;
/// The widths of the skeleton names standing in for content that loads, varied so they read as
/// names rather than as a grid.
const SKELETON_WIDTHS: [f32; 3] = [120., 168., 96.];

/// What the content of a Space is drawn from, besides the Space and its content.
pub(super) struct ContentContext<'a> {
    pub(super) session: &'a Entity<Session>,
    pub(super) selection: &'a Selection,
    pub(super) reveal: &'a RevealMark,
    pub(super) favorites: &'a WorkspaceFavorites,
}

/// The content of a Space while it is open, or folding away once it is closed.
pub(super) fn space_content(
    context: &ContentContext,
    space: &Space,
    content: &SpaceContentState,
    expanded: bool,
    cx: &App,
) -> impl IntoElement {
    let rows = ContentRows {
        session: context.session,
        space,
        selection: context.selection,
        reveal: Some(context.reveal),
        favorites: context.favorites,
        cx,
    };
    let content = rows.build(content);
    // Each state fades in over the last one, such as the loaded content over its skeleton.
    let stack = fade_in(row_stack(content.rows), content.state);
    let id = format!("space-content-{}", space.id);
    folding(id, stack, content.shown_rows, expanded)
}

/// `rows` folding open under the row they belong to as it is `expanded`, and folding back:
/// their box grows to the `row_count` rows that show, on a spring, while they fade in.
pub(super) fn folding(
    id: String,
    rows: impl IntoElement,
    row_count: usize,
    expanded: bool,
) -> impl IntoElement {
    let full_height = (ROW_HEIGHT + ROW_GAP) * row_count as f32;
    let (height, shown) = if expanded {
        (full_height, 1.)
    } else {
        (0., 0.)
    };
    // The fade follows the fold and not the height: a box that only changes height, as a
    // Folder opens inside it, stays opaque.
    let rows = div().child(rows).with_spring(
        SharedString::from(format!("{id}-shown")),
        SpringAnimation::new(motion::RESIZE).to(shown).from(0.),
        |rows, shown| rows.opacity(shown.clamp(0., 1.)),
    );
    v_flex().overflow_hidden().child(rows).with_spring(
        SharedString::from(id),
        SpringAnimation::new(motion::RESIZE).to(height).from(0.),
        |body, height| body.h(px(height.max(0.))),
    )
}

/// Rows stacked under the row they belong to, each a gap below the last.
pub(super) fn row_stack(rows: Vec<AnyElement>) -> Div {
    v_flex().pt(px(ROW_GAP)).gap(px(ROW_GAP)).children(rows)
}

/// The content of a Space in one of its states.
struct BuiltContent {
    /// The name of the state, which keys its fade.
    state: &'static str,
    /// How many rows show: the Lists of a collapsed Folder do not count.
    shown_rows: usize,
    /// One element per row, or per Folder with its Lists.
    rows: Vec<AnyElement>,
}

/// What the rows of one Space are built from.
struct ContentRows<'a> {
    session: &'a Entity<Session>,
    space: &'a Space,
    selection: &'a Selection,
    /// Marks the row of a Folder being revealed. None for the rows of Lists alone, which are
    /// not revealed.
    reveal: Option<&'a RevealMark>,
    /// The Favorites of the Workspace, which each row can mark its Folder or its List as.
    favorites: &'a WorkspaceFavorites,
    cx: &'a App,
}

impl ContentRows<'_> {
    fn build(&self, content: &SpaceContentState) -> BuiltContent {
        let rows = |state, rows: Vec<AnyElement>| BuiltContent {
            state,
            shown_rows: rows.len(),
            rows,
        };
        match content {
            SpaceContentState::Loading => rows(
                "loading",
                SKELETON_WIDTHS.into_iter().map(skeleton_row).collect(),
            ),
            SpaceContentState::Failed(error) => rows(
                "failed",
                vec![message_row(
                    space_content_failure_message(error),
                    rgb(colors().danger).into(),
                )],
            ),
            SpaceContentState::Loaded(content) if content.is_empty() => rows(
                "empty",
                vec![message_row(
                    "This Space is empty.".into(),
                    rgb(colors().muted).into(),
                )],
            ),
            SpaceContentState::Loaded(content) => self.loaded(content),
        }
    }

    fn loaded(&self, content: &SpaceContent) -> BuiltContent {
        let mut shown_rows = content.folders.len() + content.folderless_lists.len();
        let mut rows = Vec::with_capacity(shown_rows);
        for folder in &content.folders {
            let expanded = self.selection.is_folder_expanded(&folder.id);
            if expanded {
                shown_rows += folder.lists.len();
            }
            rows.push(self.folder_section(folder, expanded));
        }
        rows.extend(
            content
                .folderless_lists
                .iter()
                .map(|list| self.list_row(list, None, FOLDERLESS_LIST_PADDING)),
        );
        BuiltContent {
            state: "loaded",
            shown_rows,
            rows,
        }
    }

    /// A Folder: its row, which expands and collapses it, over its Lists, folding open under it.
    fn folder_section(&self, folder: &Folder, expanded: bool) -> AnyElement {
        let id = format!("folder-lists-{}", folder.id);
        let lists = folding(id, self.lazy_lists(folder), folder.lists.len(), expanded);
        let mark = self.reveal.and_then(|reveal| reveal.folder(&folder.id));
        v_flex()
            .flex_none()
            .children(mark)
            .child(self.folder_row(folder, expanded))
            .child(lists)
            .into_any_element()
    }

    /// The Lists of `folder`, built only while they show: a collapsed Folder costs its row.
    fn lazy_lists(&self, folder: &Folder) -> LazyBlock {
        let (session, favorites) = (self.session.clone(), self.favorites.clone());
        let (space, folder_id) = (self.space.clone(), folder.id.clone());
        LazyBlock::new(SharedString::from(folder.id.clone()), move |_, cx| {
            folder_lists(&session, &favorites, &space, &folder_id, cx)
        })
    }

    /// A Folder: its icon, its name, and the chevron of whether its Lists show, in ink while its
    /// Folder page is the one open. Clicking it opens that page; clicking the chevron expands or
    /// collapses it. Its context menu, and its star under the pointer, mark it as a Favorite.
    fn folder_row(&self, folder: &Folder, expanded: bool) -> impl IntoElement {
        let selected = self
            .selection
            .selected_folder()
            .is_some_and(|selected| selected.folder.id == folder.id);
        let open = {
            let session = self.session.clone();
            let (space_id, folder_id) = (self.space.id.clone(), folder.id.clone());
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                session.update(cx, |session, cx| {
                    session.open_folder(&space_id, &folder_id, cx)
                });
            }
        };
        let icon_color: Hsla = if selected {
            rgb(colors().surface).into()
        } else {
            rgb(colors().muted).into()
        };
        let row_id = format!("folder-{}", folder.id);
        let favorite = self.favorite_folder(folder);
        let star = star_button(&row_id, &favorite, self.favorites, icon_color, self.cx);
        HoverSurface::new(SharedString::from(row_id), px(RADIUS_ROW))
            .ink(selected)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(ROW_HEIGHT))
            .pl(px(FOLDER_PADDING))
            .pr(px(ROW_END_PADDING))
            .when(selected, |row| row.font_weight(FontWeight::MEDIUM))
            .on_click(open)
            .child(
                Icon::new(IconName::Folder)
                    .size(px(FOLDER_ICON_SIZE))
                    .text_color(icon_color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(folder.name.clone()),
            )
            .revealed(star)
            .child(folder_toggle(self.session, folder, expanded, icon_color))
            .context_menu(self.menu_of(favorite))
    }

    /// `folder` of the Space, as a Favorite.
    fn favorite_folder(&self, folder: &Folder) -> Favorite {
        Favorite::Folder(FavoriteFolder {
            id: folder.id.clone(),
            name: folder.name.clone(),
            space_id: self.space.id.clone(),
            space_name: self.space.name.clone(),
        })
    }

    /// `list` of the Space, in `folder` for a List in one, as a Favorite.
    fn favorite_list(&self, list: &List, folder: Option<&Folder>) -> Favorite {
        Favorite::List(FavoriteList {
            list: list.clone(),
            space_id: self.space.id.clone(),
            space_name: self.space.name.clone(),
            folder_name: folder.map(|folder| folder.name.clone()),
        })
    }

    /// The context menu of the row of `favorite`, which marks it as a Favorite or takes it out
    /// of them.
    fn menu_of(
        &self,
        favorite: Favorite,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let favorites = self.favorites.clone();
        move |menu, _, cx| favorite_menu(menu, &favorite, &favorites, cx)
    }

    /// The rows of the Lists of `folder`.
    fn lists_in(&self, folder: &Folder) -> Div {
        let rows = folder
            .lists
            .iter()
            .map(|list| self.list_row(list, Some(folder), LIST_IN_FOLDER_PADDING));
        row_stack(rows.collect())
    }

    /// A List, after the mark of its colour, in ink while it is the one open. Clicking it opens
    /// it.
    fn list_row(&self, list: &List, folder: Option<&Folder>, padding: f32) -> AnyElement {
        let selected_list = self.selection.selected_list();
        let selected = selected_list.is_some_and(|selected| selected.list.id == list.id);
        let open = {
            let session = self.session.clone();
            let selection = SelectedList {
                list: list.clone(),
                space_name: self.space.name.clone(),
                folder_name: folder.map(|folder| folder.name.clone()),
            };
            move |_: &_, _: &mut Window, cx: &mut App| {
                session.update(cx, |session, cx| session.select_list(selection.clone(), cx));
            }
        };
        let end_padding = if selected {
            SELECTED_ROW_END_PADDING
        } else {
            ROW_END_PADDING
        };
        let row_id = format!("list-{}", list.id);
        let favorite = self.favorite_list(list, folder);
        let rest_color: Hsla = if selected {
            rgb(colors().surface).into()
        } else {
            rgb(colors().muted).into()
        };
        let star = star_button(&row_id, &favorite, self.favorites, rest_color, self.cx);
        HoverSurface::new(SharedString::from(row_id), px(RADIUS_ROW))
            .ink(selected)
            .flex()
            .flex_none()
            .items_center()
            .h(px(ROW_HEIGHT))
            .pl(px(padding - LIST_MARK_GUTTER))
            .pr(px(end_padding))
            .when(selected, |row| row.font_weight(FontWeight::MEDIUM))
            .on_click(open)
            .child(list_mark(list))
            .child(div().flex_1().min_w_0().truncate().child(list.name.clone()))
            .revealed(star)
            .context_menu(self.menu_of(favorite))
            .into_any_element()
    }
}

/// The colour ClickUp gives `list`, as a dot in the gutter before its name, or the gutter alone.
fn list_mark(list: &List) -> Div {
    let dot = clickup_color(list.color.as_deref()).map(|color| status_dot(color.into()));
    div().flex_none().w(px(LIST_MARK_GUTTER)).children(dot)
}

fn row(padding: f32) -> Div {
    h_flex()
        .flex_none()
        .h(px(ROW_HEIGHT))
        .pl(px(padding))
        .pr(px(ROW_END_PADDING))
        .items_center()
        .gap(px(8.))
}

/// The Lists of the Folder `folder_id` of `space`, read from the Session as they come to show.
fn folder_lists(
    session: &Entity<Session>,
    favorites: &WorkspaceFavorites,
    space: &Space,
    folder_id: &str,
    cx: &App,
) -> AnyElement {
    let state = session.read(cx);
    let content = state.space_content(&space.id);
    let (SessionState::SignedIn { selection, .. }, Some(SpaceContentState::Loaded(content))) =
        (state.state(), content)
    else {
        return div().into_any_element();
    };
    let rows = ContentRows {
        session,
        space,
        selection,
        reveal: None,
        favorites,
        cx,
    };
    let folder = content.folders.iter().find(|folder| folder.id == folder_id);
    match folder {
        Some(folder) => rows.lists_in(folder).into_any_element(),
        None => div().into_any_element(),
    }
}

/// The chevron of a Folder row, which expands or collapses the Folder without opening its page.
fn folder_toggle(
    session: &Entity<Session>,
    folder: &Folder,
    expanded: bool,
    color: Hsla,
) -> impl IntoElement {
    let toggle = {
        let session = session.clone();
        let folder_id = folder.id.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            // The row under it opens the Folder page: the chevron only folds.
            cx.stop_propagation();
            session.update(cx, |session, cx| session.toggle_folder(&folder_id, cx));
        }
    };
    div()
        .id(SharedString::from(format!("folder-toggle-{}", folder.id)))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(FOLDER_TOGGLE_SIDE))
        .on_click(toggle)
        .child(chevron(expanded, color))
}

fn message_row(message: SharedString, color: Hsla) -> AnyElement {
    row(FOLDERLESS_LIST_PADDING)
        .child(div().min_w_0().truncate().text_color(color).child(message))
        .into_any_element()
}

/// A row of content still loading: a square for its icon, a bar for its name.
fn skeleton_row(width: f32) -> AnyElement {
    row(FOLDER_PADDING)
        .child(Skeleton::new().size(px(FOLDER_ICON_SIZE)))
        .child(Skeleton::new().w(px(width)).h(px(12.)))
        .into_any_element()
}
