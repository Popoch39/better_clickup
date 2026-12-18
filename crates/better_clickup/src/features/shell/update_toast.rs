//! The toast that tells a newer release is installed, in the bottom right corner of the shell,
//! with the button that restarts into it. It rises in once the install ends and stays until it
//! is closed or the app restarts. A view of its own, cached by the shell: its animation draws the
//! toast again, and not the shell under it.

use gpui_kit::assets::IconName;
use gpui_kit::base::Presence;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StyleRefinement, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::components::{Button, ButtonKind, CloseButton};
use crate::features::toasts::restart_into_update;
use crate::theme::metrics::{RADIUS_CARD, lifted_shadow};
use crate::theme::motion::{self, CONTROL};
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;
use crate::updates::{Release, UpdateCheck, UpdateState};

const WIDTH: f32 = 380.;
const HEIGHT: f32 = 64.;
/// Clear of the corner, and of the frame counter of debug builds under it.
const MARGIN: f32 = 16.;
const BOTTOM: f32 = 40.;
const MARK_SIDE: f32 = 32.;
const ICON_SIZE: f32 = 16.;
const CLOSE_SIDE: f32 = 28.;
const CLOSE_ICON_SIZE: f32 = 14.;
/// How far below its place the toast starts as it rises in, in logical pixels.
const RISE: f32 = 8.;

pub struct UpdateToast {
    check: Entity<UpdateCheck>,
    /// The release installed, once there is one.
    installed: Option<Release>,
    /// Closed by the user: it does not show again until the next launch.
    dismissed: bool,
    _check_changed: Subscription,
}

impl UpdateToast {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let check = UpdateCheck::global(cx);
        let check_changed = cx.observe(&check, |toast, check, cx| {
            let installed = installed_release(check.read(cx).state());
            if installed != toast.installed {
                toast.installed = installed;
                cx.notify();
            }
        });
        let installed = installed_release(check.read(cx).state());
        Self {
            check,
            installed,
            dismissed: false,
            _check_changed: check_changed,
        }
    }

    /// Where the toast lies: the bottom right corner of the shell. A cached view is laid out from
    /// this style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .absolute()
            .bottom(px(BOTTOM))
            .right(px(MARGIN))
            .w(px(WIDTH))
            .h(px(HEIGHT))
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        if !self.dismissed {
            self.dismissed = true;
            cx.notify();
        }
    }

    /// The toast telling `release` is installed, faded in and risen by `progress` from 0 to 1.
    fn toast(&self, release: &Release, progress: f32, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .id("update-toast")
            .relative()
            .top(px(RISE * (1. - progress)))
            .opacity(progress)
            .size_full()
            .gap(px(12.))
            .pl(px(14.))
            .pr(px(8.))
            .rounded(px(RADIUS_CARD))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .shadow(lifted_shadow(1.))
            // The shell under the toast takes no pointer through it.
            .occlude()
            .child(mark())
            .child(text(release))
            .child(self.restart_button())
            .child(self.close_button(cx))
            .into_any_element()
    }

    fn restart_button(&self) -> Button {
        let check = self.check.clone();
        Button::new("update-toast-restart", ButtonKind::Accent, "Restart")
            .hug()
            .on_click(move |_, _, cx| restart_into_update(&check, cx))
    }

    fn close_button(&self, cx: &mut Context<Self>) -> CloseButton {
        let toast = cx.entity();
        CloseButton::new("update-toast-close", px(CLOSE_SIDE), px(CLOSE_ICON_SIZE))
            .foreground(rgb(colors().muted))
            .on_click(move |_, _, cx| toast.update(cx, |toast, cx| toast.dismiss(cx)))
    }
}

impl Render for UpdateToast {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.installed.is_some() && !self.dismissed;
        let presence = Presence::new("update-toast-presence", shown)
            .transition(motion::eased(CONTROL))
            .sample(window, cx);
        let toast = match self.installed.clone() {
            Some(release) if presence.should_render() => {
                Some(self.toast(&release, presence.progress, cx))
            }
            _ => None,
        };
        div().size_full().children(toast)
    }
}

/// The release `state` says is installed.
fn installed_release(state: &UpdateState) -> Option<Release> {
    match state {
        UpdateState::Installed(release) => Some(release.clone()),
        _ => None,
    }
}

/// The round mark at the start of the toast: an arrow up, on the tint of success.
fn mark() -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MARK_SIDE))
        .rounded_full()
        .bg(rgb(colors().success_soft))
        .child(
            Icon::new(IconName::ArrowUp)
                .size(px(ICON_SIZE))
                .text_color(rgb(colors().success)),
        )
}

/// What the toast says: the version installed, and that a restart runs it.
fn text(release: &Release) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors().ink))
                .truncate()
                .child(format!("Better ClickUp {} is ready", release.version())),
        )
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(colors().muted))
                .truncate()
                .child("Restart to start using it."),
        )
}

#[cfg(test)]
mod tests {
    use super::installed_release;
    use crate::updates::UpdateState;

    #[test]
    fn shows_nothing_before_a_release_is_installed() {
        assert_eq!(installed_release(&UpdateState::Checking), None);
    }
}
