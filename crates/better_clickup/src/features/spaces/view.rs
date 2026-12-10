//! The Spaces screen: the Authorized User, then every Workspace with its Spaces.

use clickup::AuthorizedUser;
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::space_tree::{space_skeleton, workspace_section};
use crate::components::Skeleton;
use crate::format::failure_message;
use crate::session::{Overview, Session};
use crate::theme::motion::fade_in;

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
