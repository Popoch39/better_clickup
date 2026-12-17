//! What the window shows while the Session saved at the last launch opens: the mark building in
//! over its baseline, in the middle of the window, then holding still until the shell or the
//! sign-in screen takes its place.

use std::time::Duration;

use gpui_kit::component::v_flex;
use gpui_kit::{
    Animation, App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, px,
    rgb,
};

use crate::components::AppLogo;
use crate::theme::motion::{EASE, delayed};
use crate::theme::palette::colors;

const MARK_HEIGHT: f32 = 56.;
const BASELINE_WIDTH: f32 = 120.;
/// The baseline draws in from the left first; the mark builds in over it a beat later.
const BASELINE_DRAW: Duration = Duration::from_millis(260);
const MARK_DELAY: Duration = Duration::from_millis(120);

#[derive(IntoElement)]
pub(super) struct LaunchSplash;

impl RenderOnce for LaunchSplash {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let baseline = delayed(
            div().h(px(1.)).bg(rgb(colors().border_strong)),
            "launch-baseline",
            Duration::ZERO,
            Animation::new(BASELINE_DRAW).with_easing(|progress| EASE.sample(progress)),
            |baseline, length| baseline.w(px(BASELINE_WIDTH * length)),
        );
        let lockup = v_flex()
            .items_center()
            .child(
                AppLogo::new()
                    .height(MARK_HEIGHT)
                    .build_in("launch-logo", MARK_DELAY),
            )
            // The baseline grows from its left end: it sits in a box as wide as it ends.
            .child(div().w(px(BASELINE_WIDTH)).child(baseline));
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(rgb(colors().background))
            .child(lockup)
    }
}
