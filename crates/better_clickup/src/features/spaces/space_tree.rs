//! The tree of the Spaces screen: each Workspace with its Space rows, which expand and collapse
//! in place to show the content of the Space.

use clickup::{Space, WorkspaceOverview};
use gpui_kit::assets::IconName;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, App, ClickEvent, Div, Entity, IntoElement, ParentElement as _, SharedString,
    SpringAnimation, Styled as _, Window, px, radians,
};

use super::space_content::{ROW_HEIGHT, space_content};
use crate::components::{HoverRow, Skeleton, SpaceMarker};
use crate::format::spaces_failure_message;
use crate::session::Session;
use crate::theme::motion;

/// A Space row still loading: its chevron, its marker and its name.
pub(super) fn space_skeleton(name_width: f32) -> Div {
    h_flex()
        .h(px(ROW_HEIGHT))
        .items_center()
        .gap_2()
        .child(Skeleton::new().size_4())
        .child(Skeleton::new().size_6())
        .child(Skeleton::new().w(px(name_width)).h_3())
}

pub(super) fn workspace_section(
    session: &Entity<Session>,
    entry: &WorkspaceOverview,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let section = v_flex()
        .gap_2()
        .child(Label::new(entry.workspace.name.clone()));
    match &entry.spaces {
        Ok(spaces) if spaces.is_empty() => section
            .child(Label::new("No Spaces in this Workspace.").text_color(theme.muted_foreground)),
        Ok(spaces) => section
            .child(v_flex().children(spaces.iter().map(|space| space_section(session, space, cx)))),
        Err(error) => {
            section.child(Label::new(spaces_failure_message(error)).text_color(theme.danger))
        }
    }
}

/// A Space: its row, which expands and collapses it, then its content once it was expanded.
fn space_section(session: &Entity<Session>, space: &Space, cx: &App) -> Div {
    let opened = session.read(cx).opened_space(&space.id);
    let expanded = opened.is_some_and(|opened| opened.expanded);
    v_flex()
        .child(space_row(session, space, expanded, cx))
        .when_some(opened, |section, opened| {
            section.child(space_content(
                &space.id,
                &opened.content,
                opened.expanded,
                cx,
            ))
        })
}

fn space_row(session: &Entity<Session>, space: &Space, expanded: bool, cx: &App) -> HoverRow {
    let muted = cx.theme().muted_foreground;
    let toggle = {
        let session = session.clone();
        let space_id = space.id.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            session.update(cx, |session, cx| session.toggle_space(&space_id, cx));
        }
    };
    HoverRow::new(SharedString::from(format!("space-{}", space.id)))
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .gap_2()
        .px_1()
        .rounded_sm()
        .on_click(toggle)
        .child(chevron(expanded, cx))
        .child(SpaceMarker::new(space, cx))
        .child(Label::new(space.name.clone()).min_w_0().truncate())
        .when(space.private, |row| {
            row.child(Icon::new(IconName::Lock).small().text_color(muted))
        })
}

/// Points right while the Space is collapsed and turns down as it expands.
fn chevron(expanded: bool, cx: &App) -> impl IntoElement {
    Icon::new(IconName::ChevronRight)
        .small()
        .text_color(cx.theme().muted_foreground)
        .with_spring(
            "chevron",
            SpringAnimation::new(motion::TURN).to(expanded),
            |icon, turned| icon.rotate(radians(turned.0 * std::f32::consts::FRAC_PI_2)),
        )
}
