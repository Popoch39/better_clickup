//! The sign-in screen: a masked Personal API Token field and the action that opens a Session.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, px,
};

use crate::failure_message::failure_message;
use crate::motion::fade_in;
use crate::session::{Session, SessionState};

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
            InputEvent::PressEnter { .. } => this.submit(cx),
            // The Sign in button follows whether the field is empty.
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

    /// Whether a sign-in can start: there is a token to send and none is being validated.
    fn can_submit(&self, cx: &Context<Self>) -> bool {
        let signing_in = self.session.read(cx).state().is_signing_in();
        !signing_in && !self.token_input.read(cx).value().trim().is_empty()
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let token = self.token_input.read(cx).value();
        self.session
            .update(cx, |session, cx| session.sign_in(&token, cx));
    }
}

impl Render for SignInView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let can_submit = self.can_submit(cx);
        let state = self.session.read(cx).state();
        let signing_in = state.is_signing_in();
        let failure = state.sign_in_error().map(failure_message);
        let form =
            v_flex()
                .w(px(FORM_WIDTH))
                .gap_3()
                .child(Label::new("Sign in to ClickUp"))
                .child(Input::new(&self.token_input).disabled(signing_in))
                .child(
                    Button::new("sign-in")
                        .primary()
                        .label(if signing_in {
                            "Signing in\u{2026}"
                        } else {
                            "Sign in"
                        })
                        .loading(signing_in)
                        .disabled(!can_submit)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                )
                .children(failure.map(|message| {
                    fade_in(Label::new(message).text_color(danger), "sign-in-failure")
                }));
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(form)
    }
}
