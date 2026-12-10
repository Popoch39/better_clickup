//! The sign-in screen: the action that opens a Session through ClickUp OAuth in the browser,
//! when there is an OAuth App, and a masked Personal API Token field.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnimationElement, App, AppContext as _, Context, Div, Entity, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div, px,
};

use crate::failure_message::sign_in_failure_message;
use crate::motion::fade_in;
use crate::session::{Session, SessionState};
use crate::sign_in::SignInMethod;

const FORM_WIDTH: f32 = 360.;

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
            // The token button follows whether the field is empty.
            InputEvent::Change => cx.notify(),
            InputEvent::Focus | InputEvent::Blur => {}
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
        let button = Button::new("sign-in-with-oauth")
            .primary()
            .label(if waiting {
                "Waiting for your browser\u{2026}"
            } else {
                "Sign in with ClickUp"
            })
            .loading(waiting)
            .disabled(signing_in.is_some())
            .on_click(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.sign_in_with_oauth(cx));
            }));
        v_flex()
            .gap_3()
            .child(button)
            .when(waiting, |section| section.child(cancel_button(cx)))
    }

    fn token_section(&self, signing_in: Option<SignInMethod>, cx: &Context<Self>) -> Div {
        let checking = signing_in == Some(SignInMethod::PersonalApiToken);
        let button = Button::new("sign-in-with-token")
            .label(if checking {
                "Signing in\u{2026}"
            } else {
                "Sign in with token"
            })
            .loading(checking)
            .disabled(!self.can_submit_token(cx))
            .on_click(cx.listener(|this, _, _, cx| this.submit_token(cx)));
        v_flex()
            .gap_3()
            .child(Input::new(&self.token_input).disabled(signing_in.is_some()))
            .child(button)
    }
}

impl Render for SignInView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let has_oauth_app = session.has_oauth_app();
        let signing_in = session.state().signing_in_with();
        let note = note(session, cx);
        let form = v_flex()
            .w(px(FORM_WIDTH))
            .gap_3()
            .child(Label::new("Sign in to ClickUp"))
            .when(has_oauth_app, |form| {
                form.child(self.oauth_section(signing_in, cx))
                    .child(or_separator(cx))
            })
            .child(self.token_section(signing_in, cx))
            .children(note);
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(form)
    }
}

fn cancel_button(cx: &Context<SignInView>) -> AnimationElement<Button> {
    let button = Button::new("cancel-sign-in")
        .ghost()
        .label("Cancel")
        .on_click(cx.listener(|this, _, _, cx| {
            this.session.update(cx, |session, cx| session.sign_out(cx));
        }));
    fade_in(button, "cancel-sign-in")
}

/// A rule on each side of "or", between the two ways to sign in.
fn or_separator(cx: &App) -> Div {
    let theme = cx.theme();
    let rule = || div().flex_1().h(px(1.)).bg(theme.border);
    h_flex()
        .items_center()
        .gap_2()
        .child(rule())
        .child(Label::new("or").text_color(theme.muted_foreground))
        .child(rule())
}

/// What the screen says under the form: what to do in the browser, or why the last sign-in
/// failed. Each fades in when it appears.
fn note(session: &Session, cx: &App) -> Option<AnimationElement<Label>> {
    let theme = cx.theme();
    let state = session.state();
    if state.signing_in_with() == Some(SignInMethod::OAuth) {
        let hint = Label::new("Authorize Better ClickUp in your browser to continue.")
            .text_color(theme.muted_foreground);
        return Some(fade_in(hint, "sign-in-waiting"));
    }
    let failure = Label::new(sign_in_failure_message(state.sign_in_error()?));
    Some(fade_in(failure.text_color(theme.danger), "sign-in-failure"))
}
