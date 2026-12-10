//! The content of the main window. It only reads the Session.

use std::time::SystemTime;

use clickup::Error;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window,
};

use crate::TOKEN_VARIABLE;
use crate::session::{Session, SessionState};
use crate::spaces_view::spaces_screen;

pub struct RootView {
    session: Entity<Session>,
    _session_changed: Subscription,
}

impl RootView {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |_, _, cx| cx.notify());
        Self {
            session,
            _session_changed: session_changed,
        }
    }
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let content = v_flex().size_full().items_center().justify_center().gap_2();
        match self.session.read(cx).state() {
            SessionState::SignedOut { error: None } => {
                content.child(Label::new("Not signed in")).child(
                    Label::new(format!(
                        "No Personal API Token: set {TOKEN_VARIABLE} and start again."
                    ))
                    .text_color(theme.muted_foreground),
                )
            }
            SessionState::SignedOut { error: Some(error) } => content
                .child(Label::new("Sign-in failed"))
                .child(Label::new(failure_message(error)).text_color(theme.danger)),
            SessionState::SigningIn => content.child(Label::new("Signing in\u{2026}")),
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
