//! The Updates panel of the Preferences page: the version of this build, and the button that asks
//! GitHub for a newer release, with what the check found beside it. A newer release installs
//! itself, then the panel offers to restart into it; a build that cannot install it opens its
//! page in the browser, where its packages are.

use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, Div, Entity, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    px, rgb,
};

use super::panel::panel;
use crate::components::{Button, ButtonKind};
use crate::features::toasts::restart_into_update;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::updates::{Release, UpdateCheck, UpdateState};

const ICON_SIZE: f32 = 16.;
const BUTTONS_GAP: f32 = 8.;

/// The panel of `check`, drawn as it stands in `state` for the build of `version`.
pub(super) fn updates_panel(
    version: SharedString,
    state: &UpdateState,
    check: &Entity<UpdateCheck>,
) -> Div {
    let row = h_flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .children(status(state))
        .child(buttons(state, check));
    panel("Updates", format!("This is Better ClickUp {version}.")).child(row)
}

/// What the check found, fading in as it changes; nothing before the first answer, while the
/// spinner of the button tells the check is under way.
fn status(state: &UpdateState) -> Option<AnyElement> {
    let (id, line) = match state {
        UpdateState::Unchecked | UpdateState::Checking => return None,
        UpdateState::UpToDate => (
            "update-status-up-to-date",
            status_line(
                Some(sign(IconName::Check, colors().success)),
                colors().success,
                "Up to date".into(),
            ),
        ),
        UpdateState::Available(release) => (
            "update-status-available",
            status_line(
                None,
                colors().ink,
                format!("Version {} is available.", release.version()).into(),
            ),
        ),
        UpdateState::Installing(release) => (
            "update-status-installing",
            status_line(
                Some(Spinner::new().with_size(px(ICON_SIZE)).into_any_element()),
                colors().muted,
                format!("Installing version {}…", release.version()).into(),
            ),
        ),
        UpdateState::Installed(release) => (
            "update-status-installed",
            status_line(
                Some(sign(IconName::Check, colors().success)),
                colors().success,
                format!(
                    "Version {} is installed. Restart to use it.",
                    release.version()
                )
                .into(),
            ),
        ),
        UpdateState::InstallFailed(release) => (
            "update-status-install-failed",
            status_line(
                Some(sign(IconName::TriangleAlert, colors().danger)),
                colors().danger,
                format!(
                    "Couldn’t install version {} here. Download it instead.",
                    release.version()
                )
                .into(),
            ),
        ),
        UpdateState::Failed => (
            "update-status-failed",
            status_line(
                Some(sign(IconName::TriangleAlert, colors().danger)),
                colors().danger,
                "Couldn’t check for updates. Check your connection and try again.".into(),
            ),
        ),
    };
    Some(fade_in(line, id).into_any_element())
}

/// The sign `icon` of a status line, in `color`.
fn sign(icon: IconName, color: u32) -> AnyElement {
    Icon::new(icon)
        .size(px(ICON_SIZE))
        .text_color(rgb(color))
        .into_any_element()
}

/// A line of the status: an optional sign, and `text` in `color`.
fn status_line(sign: Option<AnyElement>, color: u32, text: SharedString) -> Div {
    let color: Hsla = rgb(color).into();
    h_flex()
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .text_color(color)
        .children(sign)
        .child(div().min_w_0().child(text))
}

/// What can be done from where the updates stand: restarting into an installed release,
/// downloading one that this build does not install, and checking.
fn buttons(state: &UpdateState, check: &Entity<UpdateCheck>) -> Div {
    let row = h_flex().flex_none().ml_auto().gap(px(BUTTONS_GAP));
    match state {
        UpdateState::Installing(_) => row,
        UpdateState::Installed(_) => row.child(restart_button(check)),
        UpdateState::Available(release) | UpdateState::InstallFailed(release) => row
            .child(download_button(release))
            .child(check_button(state, check)),
        _ => row.child(check_button(state, check)),
    }
}

/// Quits and starts the installed release.
fn restart_button(check: &Entity<UpdateCheck>) -> Button {
    let check = check.clone();
    Button::new("restart-to-update", ButtonKind::Accent, "Restart now")
        .hug()
        .leading(|_| Icon::new(IconName::RefreshCw).size(px(ICON_SIZE)))
        .on_click(move |_, _, cx| restart_into_update(&check, cx))
}

/// Opens the page of `release` in the browser.
fn download_button(release: &Release) -> Button {
    let page = release.page().to_owned();
    Button::new(
        "download-update",
        ButtonKind::Accent,
        format!("Download {}", release.version()),
    )
    .hug()
    .leading(|_| Icon::new(IconName::ArrowUpRight).size(px(ICON_SIZE)))
    .on_click(move |_, _, cx| cx.open_url(&page))
}

/// Asks GitHub for the latest release; a spinner turns before its label while it does.
fn check_button(state: &UpdateState, check: &Entity<UpdateCheck>) -> Button {
    let label = match state {
        UpdateState::Unchecked | UpdateState::Checking => "Check for updates",
        _ => "Check again",
    };
    let kind = match state {
        UpdateState::Available(_) | UpdateState::InstallFailed(_) => ButtonKind::Ghost,
        _ => ButtonKind::Outline,
    };
    let button = Button::new("check-for-updates", kind, label).hug();
    let button = if *state == UpdateState::Checking {
        button.leading(|_| Spinner::new().with_size(px(ICON_SIZE)))
    } else {
        button
    };
    let check = check.clone();
    button.on_click(move |_, _, cx| check.update(cx, |check, cx| check.check(cx)))
}
