//! The content of the main window. It only reads the Session.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div,
};

#[cfg(debug_assertions)]
use super::fps_counter::FpsCounter;
use crate::features::{ShellView, SignInView};
use crate::session::{Session, SessionState, SignInMethod};
use crate::theme::motion::fade_in;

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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Each screen lays itself out in the whole window, and fades in when it replaces the
        // other one.
        let (id, screen) = match self.session.read(cx).state() {
            // Restoring the Session at launch takes a moment: the window stays empty rather than
            // flash the sign-in screen before the shell.
            SessionState::SigningIn {
                method: SignInMethod::StoredSessionToken,
            } => ("restoring-screen", div().into_any_element()),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => (
                "sign-in-screen",
                self.sign_in_view.clone().into_any_element(),
            ),
            SessionState::SignedIn { .. } => {
                ("shell-screen", self.shell_view.clone().into_any_element())
            }
        };
        let screen = fade_in(div().size_full().child(screen), id);
        #[cfg(debug_assertions)]
        let screen = self.with_fps_counter(screen, cx);
        screen
    }
}
