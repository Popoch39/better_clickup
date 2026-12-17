//! The content of the main window. It only reads the Session.
//!
//! The sign-in screen lies over the shell. Once the Session opens, it holds a moment on its check,
//! then fades out as the shell comes in under it. While a Session saved at the last launch opens,
//! the mark of the app builds in over the empty window; it fades out as the shell, or the sign-in
//! screen when the Session could not open, comes in. Signing out brings the sign-in screen back,
//! rising in.

use std::time::Duration;

use gpui_kit::base::motion::MotionStatus;
use gpui_kit::base::{Presence, PresenceSample, Transition};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, rgb,
};

#[cfg(debug_assertions)]
use super::fps_counter::FpsCounter;
use super::launch_splash::LaunchSplash;
use crate::features::{ShellView, SignInView};
use crate::session::{Session, SessionState, SignInMethod};
use crate::theme::motion::{EASE, LEAVE};
use crate::theme::palette::colors;

/// How long the sign-in screen holds on its check once the Session opens, before it leaves.
const SIGNED_IN_HOLD: Duration = Duration::from_millis(420);
/// How long the sign-in screen takes to fade out over the shell.
const SIGN_IN_LEAVE: Duration = Duration::from_millis(260);

pub struct RootView {
    session: Entity<Session>,
    sign_in_view: Entity<SignInView>,
    shell_view: Entity<ShellView>,
    #[cfg(debug_assertions)]
    fps_counter: Entity<FpsCounter>,
    _session_changed: Subscription,
}

impl RootView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |_, _, cx| cx.notify());
        let sign_in_view = cx.new(|cx| SignInView::new(session.clone(), window, cx));
        let shell_view = cx.new(|cx| ShellView::new(session.clone(), window, cx));
        Self {
            session,
            sign_in_view,
            shell_view,
            #[cfg(debug_assertions)]
            fps_counter: cx.new(FpsCounter::new),
            _session_changed: session_changed,
        }
    }

    /// Lays the counter of frames over `screen`, and counts this frame: the root is drawn in
    /// every frame the window draws, since no view caches it.
    #[cfg(debug_assertions)]
    fn with_fps_counter(
        &self,
        screen: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let now = std::time::Instant::now();
        self.fps_counter
            .update(cx, |counter, _| counter.frame_drawn(now));
        div()
            .size_full()
            .relative()
            .child(screen)
            .child(self.fps_counter.clone().cached(FpsCounter::layout()))
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.session.read(cx).state();
        let signed_in = matches!(state, SessionState::SignedIn { .. });
        // Restoring the Session at launch takes a moment: the mark of the app shows meanwhile,
        // rather than flash the sign-in screen before the shell.
        let restoring = state.signing_in_with() == Some(SignInMethod::StoredCredential);
        let sign_in = sign_in_presence(!signed_in && !restoring, window, cx);
        let splash = splash_presence(restoring, window, cx);
        // The shell comes in as the sign-in screen starts to leave, not while it holds.
        let shell_shown = signed_in && sign_in.status != MotionStatus::Delayed;
        let screen = div()
            .relative()
            .size_full()
            .bg(rgb(colors().background))
            .when(shell_shown, |screen| screen.child(self.shell_view.clone()))
            .when(sign_in.should_render(), |screen| {
                screen.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .opacity(sign_in.progress)
                        .child(self.sign_in_view.clone()),
                )
            })
            .when(splash.should_render(), |screen| {
                screen.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .opacity(splash.progress)
                        .child(LaunchSplash),
                )
            });
        #[cfg(debug_assertions)]
        let screen = self.with_fps_counter(screen, cx);
        screen
    }
}

/// How far the launch splash is in, from 0 to 1, as the Session saved at the last launch is
/// `restoring` or not. It shows at once and fades out as what follows it comes in.
fn splash_presence(
    restoring: bool,
    window: &mut Window,
    cx: &mut Context<RootView>,
) -> PresenceSample {
    Presence::new("launch-splash", restoring)
        .transition(Transition::new(LEAVE).easing(EASE))
        .sample(window, cx)
}

/// How far the sign-in screen is in, from 0 to 1, as it is `shown` or not. It shows at once,
/// its parts rising in on their own, and leaves after holding on its check.
fn sign_in_presence(
    shown: bool,
    window: &mut Window,
    cx: &mut Context<RootView>,
) -> PresenceSample {
    let transition = if shown {
        Transition::new(LEAVE).easing(EASE)
    } else {
        Transition::new(SIGN_IN_LEAVE)
            .easing(EASE)
            .delay(SIGNED_IN_HOLD)
    };
    Presence::new("sign-in-screen", shown)
        .transition(transition)
        .sample(window, cx)
}
