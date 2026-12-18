//! The tree of the sidebar: the Spaces of the shown Workspace, whose rows expand and collapse in
//! place to show the content of the Space.

use clickup::{Space, WorkspaceOverview};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, App, ClickEvent, Div, Entity, FontWeight, Hsla, IntoElement,
    ParentElement as _, SharedString, SpringAnimation, Styled as _, Window, div, px, radians, rgb,
};

use super::favorite_toggle::WorkspaceFavorites;
use super::reveal::RevealMark;
use super::space_content::{ContentContext, space_content};
use crate::components::{self, HoverSurface, Skeleton, SpaceMarker};
use crate::format::spaces_failure_message;
use crate::session::{Selection, Session};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

/// The height of every row of the tree, in logical pixels.
pub(super) const ROW_HEIGHT: f32 = 32.;
/// The space between two rows of the tree.
pub(super) const ROW_GAP: f32 = 2.;
/// The extra space above each Space but the first.
const SPACE_GAP: f32 = 6.;
/// The left padding of a Space row, which its marker starts at.
const SPACE_PADDING: f32 = 8.;
const CHEVRON_SIZE: f32 = 14.;

/// The Spaces section of the sidebar: its title, then the tree of the Workspace.
pub(super) fn spaces_section(
    session: &Entity<Session>,
    entry: &WorkspaceOverview,
    selection: &Selection,
    reveal: &RevealMark,
    favorites: &WorkspaceFavorites,
    cx: &App,
) -> Div {
    let context = ContentContext {
        session,
        selection,
        reveal,
        favorites,
    };
    let section = v_flex().gap(px(ROW_GAP)).child(section_title("SPACES"));
    match &entry.spaces {
        Ok(spaces) if spaces.is_empty() => section.child(note(
            "No Spaces in this Workspace.".into(),
            rgb(colors().muted).into(),
        )),
        Ok(spaces) => section.children(spaces.iter().enumerate().map(|(index, space)| {
            space_section(&context, space, cx).when(index > 0, |section| section.mt(px(SPACE_GAP)))
        })),
        Err(error) => section.child(note(
            spaces_failure_message(error),
            rgb(colors().danger).into(),
        )),
    }
}

/// The small upper-case title of a section of the sidebar.
pub(super) fn section_title(title: &'static str) -> Div {
    components::section_title(title)
        .pl(px(SPACE_PADDING))
        .pb(px(4.))
}

/// A Space row still loading: its marker and its name.
pub(super) fn space_skeleton(name_width: f32) -> Div {
    h_flex()
        .h(px(ROW_HEIGHT))
        .pl(px(SPACE_PADDING))
        .items_center()
        .gap(px(8.))
        .child(Skeleton::new().size(px(20.)))
        .child(Skeleton::new().w(px(name_width)).h(px(12.)))
}

/// A line of text in place of the Spaces.
fn note(text: SharedString, color: Hsla) -> Div {
    div()
        .pl(px(SPACE_PADDING))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(color)
        .child(text)
}

/// A Space: its row, which expands and collapses it, then its content once it was expanded,
/// as far as it is loaded. A Space never expanded costs its row.
fn space_section(context: &ContentContext, space: &Space, cx: &App) -> Div {
    let expanded = context.selection.is_space_expanded(&space.id);
    let content = context
        .selection
        .was_space_expanded(&space.id)
        .then(|| context.session.read(cx).space_content(&space.id))
        .flatten();
    v_flex()
        .children(context.reveal.space(&space.id))
        .child(space_row(context.session, space, expanded))
        .when_some(content, |section, content| {
            section.child(space_content(context, space, content, expanded, cx))
        })
}

fn space_row(session: &Entity<Session>, space: &Space, expanded: bool) -> HoverSurface {
    let toggle = {
        let session = session.clone();
        let space_id = space.id.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            session.update(cx, |session, cx| session.toggle_space(&space_id, cx));
        }
    };
    let muted: Hsla = rgb(colors().muted).into();
    HoverSurface::new(
        SharedString::from(format!("space-{}", space.id)),
        px(RADIUS_ROW),
    )
    .flex()
    .items_center()
    .gap(px(8.))
    .h(px(ROW_HEIGHT))
    .px(px(SPACE_PADDING))
    .on_click(toggle)
    .child(SpaceMarker::new(space))
    .child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .child(space.name.clone()),
    )
    .when(space.private, |row| {
        row.child(
            Icon::new(IconName::Lock)
                .size(px(CHEVRON_SIZE))
                .text_color(muted),
        )
    })
    .child(chevron(expanded, muted))
}

/// Points right while the Space or the Folder of its row is collapsed and turns down as it
/// expands.
pub(super) fn chevron(expanded: bool, color: Hsla) -> impl IntoElement {
    Icon::new(IconName::ChevronDown)
        .size(px(CHEVRON_SIZE))
        .text_color(color)
        .with_spring(
            "chevron",
            SpringAnimation::new(motion::TURN).to(expanded),
            |icon, turned| icon.rotate(radians((turned.0 - 1.) * std::f32::consts::FRAC_PI_2)),
        )
}
