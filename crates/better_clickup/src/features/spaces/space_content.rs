//! The content of a Space, folding open under its row: its Folders, each with its Lists indented
//! once more, then its folderless Lists.
//!
//! Every line has the same height, so the height of the content is known before it is laid out
//! and the section can grow to it and fold back with a spring.

use clickup::SpaceContent;
use gpui_kit::assets::IconName;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, Div, Hsla, IntoElement, ParentElement as _, SharedString,
    SpringAnimation, Styled as _, px,
};

use crate::components::Skeleton;
use crate::format::space_content_failure_message;
use crate::session::SpaceContentState;
use crate::theme::motion::{self, fade_in};

/// The height of every line of the content, in logical pixels.
pub(super) const ROW_HEIGHT: f32 = 28.;
/// The widths of the skeleton names standing in for content that loads, varied so they read as
/// names rather than as a grid.
const SKELETON_WIDTHS: [f32; 3] = [120., 168., 96.];

/// The content of a Space while it is open, or folding away once it is closed.
pub(super) fn space_content(
    space_id: &str,
    content: &SpaceContentState,
    expanded: bool,
    cx: &App,
) -> impl IntoElement {
    let (state, rows) = content_rows(content, cx);
    let full_height = ROW_HEIGHT * rows.len() as f32;
    let target = if expanded { full_height } else { 0. };
    // Each state fades in over the last one, such as the loaded content over its skeleton.
    let rows = fade_in(v_flex().children(rows), state);
    v_flex().pl_8().overflow_hidden().child(rows).with_spring(
        SharedString::from(format!("space-content-{space_id}")),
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

/// The name of the state, which keys its fade, and one element per line.
fn content_rows(content: &SpaceContentState, cx: &App) -> (&'static str, Vec<AnyElement>) {
    let theme = cx.theme();
    match content {
        SpaceContentState::Loading => (
            "loading",
            SKELETON_WIDTHS.into_iter().map(skeleton_row).collect(),
        ),
        SpaceContentState::Failed(error) => (
            "failed",
            vec![message_row(
                space_content_failure_message(error),
                theme.danger,
            )],
        ),
        SpaceContentState::Loaded(content) if content.is_empty() => (
            "empty",
            vec![message_row(
                "This Space is empty.".into(),
                theme.muted_foreground,
            )],
        ),
        SpaceContentState::Loaded(content) => ("loaded", loaded_rows(content, cx)),
    }
}

fn loaded_rows(content: &SpaceContent, cx: &App) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    for folder in &content.folders {
        rows.push(item_row(IconName::Folder, &folder.name, false, cx));
        rows.extend(
            folder
                .lists
                .iter()
                .map(|list| item_row(IconName::List, &list.name, true, cx)),
        );
    }
    rows.extend(
        content
            .folderless_lists
            .iter()
            .map(|list| item_row(IconName::List, &list.name, false, cx)),
    );
    rows
}

fn row() -> Div {
    h_flex()
        .flex_none()
        .h(px(ROW_HEIGHT))
        .items_center()
        .gap_2()
}

/// A Folder or a List: an icon telling one from the other, then the name. The Lists of a Folder
/// are indented under it.
fn item_row(icon: IconName, name: &str, indented: bool, cx: &App) -> AnyElement {
    row()
        .when(indented, |row| row.pl_6())
        .child(
            Icon::new(icon)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(Label::new(name.to_owned()).min_w_0().truncate())
        .into_any_element()
}

fn message_row(message: SharedString, color: Hsla) -> AnyElement {
    row()
        .child(Label::new(message).text_color(color).min_w_0().truncate())
        .into_any_element()
}

/// A line of content still loading: a square for its icon, a bar for its name.
fn skeleton_row(width: f32) -> AnyElement {
    row()
        .child(Skeleton::new().size_4())
        .child(Skeleton::new().w(px(width)).h_3())
        .into_any_element()
}
