//! The content of the main window. It only reads the Session.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div,
};

use crate::motion::fade_in;
use crate::session::{Session, SessionState};
use crate::sign_in_view::SignInView;
use crate::spaces_view::spaces_screen;

pub struct RootView {
    session: Entity<Session>,
    sign_in_view: Entity<SignInView>,
    _session_changed: Subscription,
}

impl RootView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |_, _, cx| cx.notify());
        let sign_in_view = cx.new(|cx| SignInView::new(session.clone(), window, cx));
        Self {
            session,
            sign_in_view,
            _session_changed: session_changed,
        }
    }
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Each screen lays itself out in the whole window, and fades in when it replaces the
        // other one.
        let (id, screen) = match self.session.read(cx).state() {
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => (
                "sign-in-screen",
                self.sign_in_view.clone().into_any_element(),
            ),
            SessionState::SignedIn { user, overview } => (
                "spaces-screen",
                spaces_screen(&self.session, user, overview, cx).into_any_element(),
            ),
        };
        fade_in(div().size_full().child(screen), id)
    }
}
