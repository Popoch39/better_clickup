//! The Spaces screen: the Authorized User, then every Workspace with its Spaces.

use clickup::{AuthorizedUser, Space, WorkspaceOverview};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, Entity, Hsla, ImgResourceLoader, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, RenderOnce, Resource, Rgba, SharedString, SharedUri,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, black, div, img, white,
};

use crate::failure_message::{failure_message, spaces_failure_message};
use crate::session::{Overview, Session};

/// Above this relative luminance, black text reads better than white on a color.
const LIGHT_COLOR_LUMINANCE: f32 = 0.6;

pub fn spaces_screen(
    session: &Entity<Session>,
    user: &AuthorizedUser,
    overview: &Overview,
    cx: &App,
) -> Div {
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
    let header = h_flex()
        .flex_none()
        .items_center()
        .justify_between()
        .px_4()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(Label::new(user.username.clone()))
        .child(h_flex().gap_2().child(reload).child(sign_out));
    v_flex()
        .size_full()
        .child(header)
        .child(overview_body(overview, cx))
}

fn overview_body(overview: &Overview, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let message = || v_flex().flex_1().items_center().justify_center().gap_2();
    match overview {
        Overview::Loading => message()
            .child(Label::new("Loading Workspaces and Spaces\u{2026}"))
            .into_any_element(),
        Overview::Failed(error) => message()
            .child(Label::new("Could not load your Workspaces"))
            .child(Label::new(failure_message(error)).text_color(theme.danger))
            .into_any_element(),
        Overview::Loaded(workspaces) if workspaces.is_empty() => message()
            .child(Label::new("You do not belong to any Workspace."))
            .into_any_element(),
        Overview::Loaded(workspaces) => div()
            .id("overview")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                v_flex().p_4().gap_6().children(
                    workspaces
                        .iter()
                        .map(|workspace| workspace_section(workspace, cx)),
                ),
            )
            .into_any_element(),
    }
}

fn workspace_section(entry: &WorkspaceOverview, cx: &App) -> Div {
    let theme = cx.theme();
    let section = v_flex()
        .gap_2()
        .child(Label::new(entry.workspace.name.clone()));
    match &entry.spaces {
        Ok(spaces) if spaces.is_empty() => section
            .child(Label::new("No Spaces in this Workspace.").text_color(theme.muted_foreground)),
        Ok(spaces) => section.children(spaces.iter().map(|space| space_row(space, cx))),
        Err(error) => {
            section.child(Label::new(spaces_failure_message(error)).text_color(theme.danger))
        }
    }
}

fn space_row(space: &Space, cx: &App) -> Div {
    h_flex()
        .items_center()
        .gap_2()
        .child(SpaceMarker {
            avatar_url: space.avatar_url.clone().map(SharedUri::from),
            initial: initial_marker(space, cx),
        })
        .child(Label::new(space.name.clone()))
        .when(space.private, |row| {
            row.child(
                Icon::new(IconName::Lock)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
        })
}

/// The square that stands for a Space: its avatar once it has loaded, its initial otherwise.
#[derive(IntoElement)]
struct SpaceMarker {
    avatar_url: Option<SharedUri>,
    /// Shown while the avatar loads, when it fails to load and when there is none, so the row
    /// never has a hole.
    initial: Div,
}

impl RenderOnce for SpaceMarker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // gpui loads the image off the UI thread and draws the view again once it has it.
        let avatar = self
            .avatar_url
            .and_then(|url| window.use_asset::<ImgResourceLoader>(&Resource::Uri(url), cx))
            .and_then(Result::ok);
        match avatar {
            Some(avatar) => img(avatar)
                .flex_none()
                .size_6()
                .rounded_sm()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => self.initial.into_any_element(),
        }
    }
}

/// The initial of a Space on its color, or on a neutral one.
fn initial_marker(space: &Space, cx: &App) -> Div {
    let theme = cx.theme();
    let color = space
        .color
        .as_deref()
        .and_then(|color| Rgba::try_from(color).ok());
    let (background, foreground) = match color {
        Some(color) => (Hsla::from(color), readable_on(color)),
        None => (theme.muted, theme.muted_foreground),
    };
    div()
        .flex()
        .flex_none()
        .size_6()
        .items_center()
        .justify_center()
        .rounded_sm()
        .bg(background)
        .child(Label::new(initial(&space.name)).text_color(foreground))
}

/// The first letter of a name, in upper case.
fn initial(name: &str) -> SharedString {
    name.trim()
        .chars()
        .next()
        .map(|first| first.to_uppercase().collect::<String>())
        .unwrap_or_default()
        .into()
}

/// The text color that stands out on `background`.
fn readable_on(background: Rgba) -> Hsla {
    let luminance = 0.299 * background.r + 0.587 * background.g + 0.114 * background.b;
    if luminance > LIGHT_COLOR_LUMINANCE {
        black()
    } else {
        white()
    }
}
