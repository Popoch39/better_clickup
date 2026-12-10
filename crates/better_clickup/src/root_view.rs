//! The content of the main window. It only reads the Session.

use std::time::SystemTime;

use clickup::Error;
use gpui_kit::component::v_flex;
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window,
};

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
        let content = v_flex().size_full().items_center().justify_center().gap_2();
        match self.session.read(cx).state() {
            SessionState::SignedOut { .. } | SessionState::SigningIn => {
                content.child(self.sign_in_view.clone())
            }
            SessionState::SignedIn { user, overview } => {
                spaces_screen(&self.session, user, overview, cx)
            }
        }
    }
}

/// What to tell the user when a call to ClickUp fails, per kind of failure.
pub fn failure_message(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => "ClickUp rejected this Personal API Token.".into(),
        Error::Transport(_) => "Could not reach ClickUp. Check your network connection.".into(),
        Error::RateLimited { reset_at } => {
            let wait = reset_at.and_then(|at| at.duration_since(SystemTime::now()).ok());
            match wait {
                Some(wait) => format!(
                    "ClickUp rate limit reached. Try again in {} s.",
                    wait.as_secs().max(1)
                )
                .into(),
                None => "ClickUp rate limit reached. Try again in a moment.".into(),
            }
        }
        Error::Api { .. } | Error::Decode(_) => error.to_string().into(),
    }
}
