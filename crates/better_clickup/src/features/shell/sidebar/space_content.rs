//! The content of a Space, folding open under its row: its Folders, each with its Lists indented
//! once more, then its folderless Lists. Clicking a List opens it.
//!
//! Every row has the same height, so the height of the content is known before it is laid out
//! and the section can grow to it and fold back with a spring.

use clickup::{Folder, List, Space, SpaceContent};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, Div, Entity, FontWeight, Hsla, IntoElement,
    ParentElement as _, SharedString, SpringAnimation, Styled as _, Window, div, px, rgb,
};

use super::space_tree::{ROW_GAP, ROW_HEIGHT};
use crate::components::{HoverSurface, Skeleton};
use crate::format::space_content_failure_message;
use crate::session::{SelectedList, Session, SpaceContentState};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::{self, fade_in};
use crate::theme::palette::{DANGER, MUTED};

/// Where the rows of the content start, from the left edge of the tree: a Folder under its
/// Space, a List under its Folder, a List in no Folder under its Space.
const FOLDER_PADDING: f32 = 22.;
const LIST_IN_FOLDER_PADDING: f32 = 46.;
const FOLDERLESS_LIST_PADDING: f32 = 36.;
/// The right padding of a row, a little wider on the selected List.
const ROW_END_PADDING: f32 = 8.;
const SELECTED_ROW_END_PADDING: f32 = 10.;
const FOLDER_ICON_SIZE: f32 = 16.;
/// The widths of the skeleton names standing in for content that loads, varied so they read as
/// names rather than as a grid.
const SKELETON_WIDTHS: [f32; 3] = [120., 168., 96.];

/// The content of a Space while it is open, or folding away once it is closed.
pub(super) fn space_content(
    session: &Entity<Session>,
    space: &Space,
    content: &SpaceContentState,
    expanded: bool,
    selected_list_id: Option<&str>,
) -> impl IntoElement {
    let rows = ContentRows {
        session,
        space,
        selected_list_id,
    };
    let (state, rows) = rows.build(content);
    let full_height = (ROW_HEIGHT + ROW_GAP) * rows.len() as f32;
    let target = if expanded { full_height } else { 0. };
    // Each state fades in over the last one, such as the loaded content over its skeleton.
    let rows = fade_in(
        v_flex().pt(px(ROW_GAP)).gap(px(ROW_GAP)).children(rows),
        state,
    );
    v_flex().overflow_hidden().child(rows).with_spring(
        SharedString::from(format!("space-content-{}", space.id)),
        SpringAnimation::new(motion::RESIZE).to(target).from(0.),
        move |body, height| {
            let height = height.max(0.);
            let shown = if full_height > 0. {
                (height / full_height).min(1.)
            } else {
                0.
            };
            body.h(px(height)).opacity(shown)
        },
    )
}

/// What the rows of one Space are built from.
struct ContentRows<'a> {
    session: &'a Entity<Session>,
    space: &'a Space,
    selected_list_id: Option<&'a str>,
}

impl ContentRows<'_> {
    /// The name of the state, which keys its fade, and one element per row.
    fn build(&self, content: &SpaceContentState) -> (&'static str, Vec<AnyElement>) {
        match content {
            SpaceContentState::Loading => (
                "loading",
                SKELETON_WIDTHS.into_iter().map(skeleton_row).collect(),
            ),
            SpaceContentState::Failed(error) => (
                "failed",
                vec![message_row(
                    space_content_failure_message(error),
                    rgb(DANGER).into(),
                )],
            ),
            SpaceContentState::Loaded(content) if content.is_empty() => (
                "empty",
                vec![message_row(
                    "This Space is empty.".into(),
                    rgb(MUTED).into(),
                )],
            ),
            SpaceContentState::Loaded(content) => ("loaded", self.loaded(content)),
        }
    }

    fn loaded(&self, content: &SpaceContent) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        for folder in &content.folders {
            rows.push(folder_row(folder));
            rows.extend(
                folder
                    .lists
                    .iter()
                    .map(|list| self.list_row(list, Some(folder), LIST_IN_FOLDER_PADDING)),
            );
        }
        rows.extend(
            content
                .folderless_lists
                .iter()
                .map(|list| self.list_row(list, None, FOLDERLESS_LIST_PADDING)),
        );
        rows
    }

    /// A List, in ink while it is the one open. Clicking it opens it.
    fn list_row(&self, list: &List, folder: Option<&Folder>, padding: f32) -> AnyElement {
        let selected = self.selected_list_id == Some(list.id.as_str());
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
        HoverSurface::new(
            SharedString::from(format!("list-{}", list.id)),
            px(RADIUS_ROW),
        )
        .ink(selected)
        .flex()
        .flex_none()
        .items_center()
        .h(px(ROW_HEIGHT))
        .pl(px(padding))
        .pr(px(end_padding))
        .when(selected, |row| row.font_weight(FontWeight::MEDIUM))
        .on_click(open)
        .child(div().flex_1().min_w_0().truncate().child(list.name.clone()))
        .into_any_element()
    }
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

/// A Folder: its icon, then its name. Its Lists follow, indented under it.
fn folder_row(folder: &Folder) -> AnyElement {
    row(FOLDER_PADDING)
        .child(
            Icon::new(IconName::Folder)
                .size(px(FOLDER_ICON_SIZE))
                .text_color(rgb(MUTED)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(folder.name.clone()),
        )
        .into_any_element()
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
