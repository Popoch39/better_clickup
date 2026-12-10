//! The sign-in screen: the action that opens a Session through ClickUp OAuth in the browser,
//! when there is an OAuth App, and a masked Personal API Token field, on a white form in the
//! middle of the window.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationElement, App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::components::{AppLogo, Button, ButtonKind, TextField};
use crate::format::sign_in_failure_message;
use crate::session::{Session, SessionState, SignInMethod};
use crate::theme::metrics::{RADIUS_PANEL, resting_shadow};
use crate::theme::motion::fade_in;
use crate::theme::palette::{BORDER, DANGER, MUTED, SURFACE};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const FORM_WIDTH: f32 = 400.;
const FORM_PADDING: f32 = 24.;
const SECTION_GAP: f32 = 20.;
const CONTROL_GAP: f32 = 10.;
const TITLE_SIZE: f32 = 22.;

pub struct SignInView {
    session: Entity<Session>,
    token_input: Entity<InputState>,
    _subscriptions: [Subscription; 2],
}

impl SignInView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Personal API Token")
        });
        token_input.update(cx, |input, cx| input.focus(window, cx));
        let input_events = cx.subscribe(&token_input, |this, _, event, cx| match event {
            InputEvent::PressEnter { .. } => this.submit_token(cx),
            // The token button follows whether the field is empty, and the field its focus.
            InputEvent::Change | InputEvent::Focus | InputEvent::Blur => cx.notify(),
        });
        let session_changed = cx.observe_in(&session, window, Self::session_changed);
        Self {
            session,
            token_input,
            _subscriptions: [input_events, session_changed],
        }
    }

    fn session_changed(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Once the Session is open the token lives there only: the field forgets it, so that
        // signing out comes back to an empty screen.
        if matches!(session.read(cx).state(), SessionState::SignedIn { .. }) {
            self.token_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    /// Whether a token sign-in can start: there is a token to send and no sign-in under way.
    fn can_submit_token(&self, cx: &App) -> bool {
        let signing_in = self.session.read(cx).state().is_signing_in();
        !signing_in && !self.token_input.read(cx).value().trim().is_empty()
    }

    fn submit_token(&mut self, cx: &mut Context<Self>) {
        if !self.can_submit_token(cx) {
            return;
        }
        let token = self.token_input.read(cx).value();
        self.session
            .update(cx, |session, cx| session.sign_in_with_token(&token, cx));
    }

    /// The OAuth button, with the action that cancels the sign-in while it waits for the
    /// browser.
    fn oauth_section(&self, signing_in: Option<SignInMethod>, cx: &Context<Self>) -> Div {
        let waiting = signing_in == Some(SignInMethod::OAuth);
        let label = if waiting {
            "Waiting for your browser\u{2026}"
        } else {
            "Sign in with ClickUp"
        };
        let button = Button::new("sign-in-with-oauth", ButtonKind::Ink, label)
            .loading(waiting)
            .disabled(signing_in.is_some() && !waiting)
            .on_click(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.sign_in_with_oauth(cx));
            }));
        v_flex()
            .gap(px(CONTROL_GAP))
            .child(button)
            .when(waiting, |section| section.child(cancel_button(cx)))
    }

    /// The token field and its button: the main action when there is no OAuth App.
    fn token_section(
        &self,
        signing_in: Option<SignInMethod>,
        kind: ButtonKind,
        cx: &Context<Self>,
    ) -> Div {
        let checking = signing_in == Some(SignInMethod::PersonalApiToken);
        let label = if checking {
            "Signing in\u{2026}"
        } else {
            "Sign in with token"
        };
        let button = Button::new("sign-in-with-token", kind, label)
            .loading(checking)
            .disabled(!checking && !self.can_submit_token(cx))
            .on_click(cx.listener(|this, _, _, cx| this.submit_token(cx)));
        v_flex()
            .gap(px(CONTROL_GAP))
            .child(TextField::new("token-field", &self.token_input).disabled(signing_in.is_some()))
            .child(button)
    }
}

impl Render for SignInView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let has_oauth_app = session.has_oauth_app();
        let signing_in = session.state().signing_in_with();
        let note = note(session);
        let token_kind = if has_oauth_app {
            ButtonKind::Ghost
        } else {
            ButtonKind::Ink
        };
        let form = form()
            .child(heading())
            .when(has_oauth_app, |form| {
                form.child(self.oauth_section(signing_in, cx))
                    .child(or_separator())
            })
            .child(self.token_section(signing_in, token_kind, cx))
            .children(note);
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(form)
    }
}

/// The white surface the form sits on.
fn form() -> Div {
    v_flex()
        .w(px(FORM_WIDTH))
        .p(px(FORM_PADDING))
        .gap(px(SECTION_GAP))
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(RADIUS_PANEL))
        .shadow(resting_shadow())
}

/// The mark, the title and what signing in takes.
fn heading() -> Div {
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .child("Sign in to ClickUp");
    let hint = div()
        .text_color(rgb(MUTED))
        .child("Use your ClickUp account or a Personal API Token.");
    v_flex()
        .gap(px(CONTROL_GAP))
        .child(AppLogo)
        .child(v_flex().gap_1().child(title).child(hint))
}

fn cancel_button(cx: &Context<SignInView>) -> AnimationElement<Div> {
    let button = Button::new("cancel-sign-in", ButtonKind::Ghost, "Cancel").on_click(cx.listener(
        |this, _, _, cx| {
            this.session.update(cx, |session, cx| session.sign_out(cx));
        },
    ));
    fade_in(div().child(button), "cancel-sign-in")
}

/// A rule on each side of "or", between the two ways to sign in.
fn or_separator() -> Div {
    let rule = || div().flex_1().h(px(1.)).bg(rgb(BORDER));
    h_flex()
        .items_center()
        .gap(px(CONTROL_GAP))
        .child(rule())
        .child(
            div()
                .text_size(px(SMALL_TEXT_SIZE))
                .text_color(rgb(MUTED))
                .child("or"),
        )
        .child(rule())
}

/// What the screen says under the form: what to do in the browser, or why the last sign-in
/// failed. Each fades in when it appears.
fn note(session: &Session) -> Option<AnimationElement<Div>> {
    let state = session.state();
    if state.signing_in_with() == Some(SignInMethod::OAuth) {
        let hint = div()
            .text_color(rgb(MUTED))
            .child("Authorize Better ClickUp in your browser to continue.");
        return Some(fade_in(hint, "sign-in-waiting"));
    }
    let failure = div()
        .text_color(rgb(DANGER))
        .child(sign_in_failure_message(state.sign_in_error()?));
    Some(fade_in(failure, "sign-in-failure"))
}
