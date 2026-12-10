//! The Spaces screen: the Authorized User, then every Workspace with its Spaces.

use clickup::{AuthorizedUser, Space, WorkspaceOverview};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, ClickEvent, Div, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, SpringAnimation,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, radians,
};

use crate::failure_message::{failure_message, spaces_failure_message};
use crate::hover_row::HoverRow;
use crate::motion::{self, fade_in};
use crate::session::{Overview, Session};
use crate::skeleton::Skeleton;
use crate::space_content::{ROW_HEIGHT, space_content};
use crate::space_marker::SpaceMarker;

/// How many Workspaces, and Spaces in each, the skeleton of a loading overview shows.
const SKELETON_WORKSPACES: usize = 2;
/// The widths of the skeleton Space names, varied so they read as names rather than as a grid.
const SKELETON_SPACE_WIDTHS: [f32; 4] = [144., 96., 176., 120.];

pub fn spaces_screen(
    session: &Entity<Session>,
    user: &AuthorizedUser,
    overview: &Overview,
    cx: &App,
) -> Div {
    v_flex()
        .size_full()
        .child(header(session, user, cx))
        .child(overview_body(session, overview, cx))
}

fn header(session: &Entity<Session>, user: &AuthorizedUser, cx: &App) -> Div {
    let reload = {
        let session = session.clone();
        Button::new("reload")
            .label("Reload")
            .small()
            .on_click(move |_, _, cx| session.update(cx, |session, cx| session.reload(cx)))
    };
    let sign_out = {
        let session = session.clone();
        Button::new("sign-out")
            .label("Sign out")
            .small()
            .on_click(move |_, _, cx| session.update(cx, |session, cx| session.sign_out(cx)))
    };
    h_flex()
        .flex_none()
        .items_center()
        .justify_between()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(Label::new(user.username.clone()))
        .child(h_flex().gap_2().child(reload).child(sign_out))
}

/// The body of the screen. Each state fades in over the last, such as the Workspaces over their
/// skeleton.
fn overview_body(session: &Entity<Session>, overview: &Overview, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let message = || v_flex().flex_1().items_center().justify_center().gap_2();
    match overview {
        Overview::Loading => overview_skeleton().into_any_element(),
        Overview::Failed(error) => fade_in(
            message()
                .child(Label::new("Could not load your Workspaces"))
                .child(Label::new(failure_message(error)).text_color(theme.danger)),
            "overview-failed",
        )
        .into_any_element(),
        Overview::Loaded(workspaces) if workspaces.is_empty() => fade_in(
            message().child(Label::new("You do not belong to any Workspace.")),
            "overview-empty",
        )
        .into_any_element(),
        Overview::Loaded(workspaces) => fade_in(
            div()
                .id("overview")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    v_flex().p_4().gap_6().children(
                        workspaces
                            .iter()
                            .map(|workspace| workspace_section(session, workspace, cx)),
                    ),
                ),
            "overview-loaded",
        )
        .into_any_element(),
    }
}

/// Stands where the Workspaces will, laid out like them, while they load.
fn overview_skeleton() -> Div {
    let workspace = |_| {
        v_flex()
            .gap_2()
            .child(Skeleton::new().w(px(112.)).h_4())
            .child(v_flex().children(SKELETON_SPACE_WIDTHS.map(space_skeleton)))
    };
    v_flex()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .p_4()
        .gap_6()
        .children((0..SKELETON_WORKSPACES).map(workspace))
}

/// A Space row still loading: its chevron, its marker and its name.
fn space_skeleton(name_width: f32) -> Div {
    h_flex()
        .h(px(ROW_HEIGHT))
        .items_center()
        .gap_2()
        .child(Skeleton::new().size_4())
        .child(Skeleton::new().size_6())
        .child(Skeleton::new().w(px(name_width)).h_3())
}

fn workspace_section(session: &Entity<Session>, entry: &WorkspaceOverview, cx: &App) -> Div {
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
