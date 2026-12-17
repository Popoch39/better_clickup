//! The sign-in form, on its white panel: the brand on top, the stage the sign-in stands at in the
//! middle, and where the credential lives at the bottom. It keeps the step the user is on and what
//! went wrong, and follows the Session for the rest. A view of its own, which the sign-in screen
//! caches: what moves in the form draws the form again, not the sample board beside it.

use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, StyleRefinement, Styled as _, Subscription, Window, div, px, rgb,
};

use super::stage::{Stage, Step};
use super::steps::{
    TokenMessage, TokenStep, Waiting, choose_step, signed_in_step, token_step, waiting_step,
};
use super::token_check::{TokenCheck, check_token};
use crate::components::AppLogo;
use crate::format::sign_in_failure_message;
use crate::session::{Session, SessionState, SignInMethod};
use crate::theme::metrics::RADIUS_PANEL;
use crate::theme::motion::{Entrance, enter};
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const PADDING_X: f32 = 28.;
const PADDING_Y: f32 = 24.;
/// The widest the content of a stage grows.
const CONTENT_MAX_WIDTH: f32 = 360.;
const CONTENT_PADDING_Y: f32 = 40.;
/// The lockup of the app: its mark, as high as the name beside it stands tall, and its name.
const BRAND_MARK_HEIGHT: f32 = 24.;
const BRAND_SIZE: f32 = 15.;
const BRAND_GAP: f32 = 10.;

/// The brand and the note at the bottom rise in as the screen first shows, the note a beat later.
const BRAND_ENTRANCE: Entrance = Entrance::rise(14., Duration::from_millis(320), 0);
/// The logo builds in once the brand has started to rise.
const BRAND_LOGO_DELAY: Duration = Duration::from_millis(120);
const FOOTNOTE_ENTRANCE: Entrance = Entrance::rise(14., Duration::from_millis(320), 120);
/// The content of each stage rises in as it replaces the last.
const STAGE_ENTRANCE: Entrance = Entrance::rise(8., Duration::from_millis(240), 0);

pub(super) struct SignInForm {
    session: Entity<Session>,
    token_input: Entity<InputState>,
    step: Step,
    /// What the form found wrong with the token before sending it, until the token changes.
    token_check: Option<TokenCheck>,
    /// The step that tells why the last sign-in failed: the one it started from.
    failure_on: Option<Step>,
    /// Whether the Session showed a failed sign-in, as last seen: a new failure is told once.
    had_failure: bool,
    /// How the sign-in under way got its credential, as last seen: where a failure came from.
    signing_in: Option<SignInMethod>,
    /// Whether the Session was open, as last seen.
    signed_in: bool,
    /// How many times the token was refused: each one shakes the field again.
    refusals: usize,
    _subscriptions: [Subscription; 2],
}

impl SignInForm {
    pub(super) fn new(
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("pk_\u{2026}")
        });
        let input_events = cx.subscribe_in(&token_input, window, |form, _, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => form.submit_token(window, cx),
                InputEvent::Change => form.token_changed(cx),
                // The field follows its focus.
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
            }
        });
        let session_changed = cx.observe_in(&session, window, Self::session_changed);
        let had_failure = session.read(cx).state().sign_in_error().is_some();
        Self {
            session,
            token_input,
            step: Step::Choose,
            token_check: None,
            failure_on: had_failure.then_some(Step::Choose),
            had_failure,
            signing_in: None,
            signed_in: false,
            refusals: 0,
            _subscriptions: [input_events, session_changed],
        }
    }

    /// Where the form lies on the screen: a share of its width, as high as it is. A cached view
    /// is laid out from this style, not from its content.
    pub(super) fn layout() -> StyleRefinement {
        StyleRefinement::default().flex_1().min_w_0().h_full()
    }

    /// Goes to `step`, forgetting what went wrong on the one left. The token field takes the
    /// keyboard as it shows.
    pub(super) fn go_to(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        self.token_check = None;
        self.failure_on = None;
        if step == Step::Token {
            self.token_input
                .update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    pub(super) fn sign_in_with_oauth(&mut self, cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, cx| session.sign_in_with_oauth(cx));
    }

    pub(super) fn open_oauth_page_again(&mut self, cx: &mut Context<Self>) {
        self.session.read(cx).open_oauth_page_again(cx);
    }

    /// Cancels the sign-in under way, back to the step it started from.
    pub(super) fn cancel(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| session.sign_out(cx));
    }

    /// Signs in with the token in the field, once it looks like one; else says why not, and
    /// shakes the field.
    pub(super) fn submit_token(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let token = self.token_input.read(cx).value();
        match check_token(&token) {
            TokenCheck::Plausible => {
                self.token_check = None;
                self.session
                    .update(cx, |session, cx| session.sign_in_with_token(&token, cx));
            }
            refused => {
                self.token_check = Some(refused);
                self.failure_on = None;
                self.refusals += 1;
                cx.notify();
            }
        }
    }

    /// A new token clears what was wrong with the last one.
    fn token_changed(&mut self, cx: &mut Context<Self>) {
        if self.token_check.is_some() || self.failure_on == Some(Step::Token) {
            self.token_check = None;
            self.failure_on = None;
            cx.notify();
        }
    }

    fn session_changed(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = session.read(cx).state();
        let failed = state.sign_in_error().is_some();
        let signing_in = state.signing_in_with();
        let signed_in = matches!(state, SessionState::SignedIn { .. });
        // The Session changes often once open, as it loads: the form draws again only when the
        // sign-in moves.
        let seen = (self.had_failure, self.signing_in, self.signed_in);
        if seen == (failed, signing_in, signed_in) {
            return;
        }
        if failed && !self.had_failure {
            self.take_in_failure();
        }
        if signing_in.is_some() {
            self.failure_on = None;
        }
        if signed_in && !self.signed_in {
            self.reset(window, cx);
        }
        self.had_failure = failed;
        self.signing_in = signing_in;
        self.signed_in = signed_in;
        cx.notify();
    }

    /// A sign-in just failed: the step it started from tells why, and a refused token shakes
    /// the field.
    fn take_in_failure(&mut self) {
        if self.signing_in == Some(SignInMethod::PersonalApiToken) {
            self.failure_on = Some(Step::Token);
            self.refusals += 1;
        } else {
            self.failure_on = Some(Step::Choose);
        }
    }

    /// Once the Session is open the token lives there only: the form forgets it and goes back to
    /// its first step, so that signing out comes back to an empty screen.
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step = Step::Choose;
        self.token_check = None;
        self.failure_on = None;
        self.refusals = 0;
        self.token_input
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    /// Why the last sign-in failed, when `step` is the one to tell it.
    fn failure(&self, step: Step, state: &SessionState) -> Option<SharedString> {
        if self.failure_on != Some(step) {
            return None;
        }
        state.sign_in_error().map(sign_in_failure_message)
    }

    /// What the line under the token field says.
    fn token_message(&self, state: &SessionState) -> TokenMessage {
        let reason = match self.token_check {
            Some(TokenCheck::Empty) => Some("Paste your token to sign in.".into()),
            Some(TokenCheck::Malformed) => Some(
                "This doesn\u{2019}t look like a Personal API Token: it should start with pk_."
                    .into(),
            ),
            Some(TokenCheck::Plausible) | None => self.failure(Step::Token, state),
        };
        reason.map_or(TokenMessage::Hint, TokenMessage::Refused)
    }

    /// The content of `stage`.
    fn stage_content(&self, stage: Stage, cx: &Context<Self>) -> Div {
        let state = self.session.read(cx).state();
        match stage {
            Stage::Choose => choose_step(self.failure(Step::Choose, state), cx),
            Stage::Token => {
                let shown = TokenStep {
                    input: &self.token_input,
                    message: self.token_message(state),
                    refusals: self.refusals,
                };
                token_step(shown, cx)
            }
            Stage::Authorizing => waiting_step(Waiting::Browser, cx),
            Stage::CheckingToken => waiting_step(Waiting::TokenCheck, cx),
            Stage::SignedIn => signed_in_step(),
        }
    }
}

impl Render for SignInForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.session.read(cx).state();
        let signed_in = matches!(state, SessionState::SignedIn { .. });
        let stage = Stage::of(self.step, state.signing_in_with(), signed_in);
        let content = enter(self.stage_content(stage, cx), stage.key(), STAGE_ENTRANCE);
        v_flex()
            .size_full()
            .px(px(PADDING_X))
            .py(px(PADDING_Y))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .rounded(px(RADIUS_PANEL))
            .text_color(rgb(colors().ink))
            .child(enter(brand(), "sign-in-brand", BRAND_ENTRANCE))
            .child(centred(content.into_any_element()))
            .child(enter(footnote(), "sign-in-footnote", FOOTNOTE_ENTRANCE))
    }
}

/// The lockup of the app: its mark and its name, set in lowercase as the identity draws it.
fn brand() -> Div {
    h_flex()
        .items_center()
        .gap(px(BRAND_GAP))
        .child(
            AppLogo::new()
                .height(BRAND_MARK_HEIGHT)
                .build_in("sign-in-logo", BRAND_LOGO_DELAY),
        )
        .child(
            div()
                .title_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(BRAND_SIZE))
                .child("better clickup"),
        )
}

/// `content` in the middle of the space the brand and the note leave, no wider than a stage
/// reads well.
fn centred(content: AnyElement) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .py(px(CONTENT_PADDING_Y))
        .child(div().w_full().max_w(px(CONTENT_MAX_WIDTH)).child(content))
}

/// Where the credential lives.
fn footnote() -> Div {
    div()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child("Your credential stays on this device, in the system keyring.")
}

#[cfg(test)]
mod tests {
    use gpui_kit::{TestAppContext, VisualTestContext};

    use super::*;

    /// A form on the token step, over a Session that is signed out.
    fn token_form(cx: &mut TestAppContext) -> (Entity<SignInForm>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let session = cx.new(|_| Session::new(None, Some("http://127.0.0.1:9".to_owned())));
        let (form, cx) = cx.add_window_view(|window, cx| SignInForm::new(session, window, cx));
        form.update_in(cx, |form, window, cx| form.go_to(Step::Token, window, cx));
        (form, cx)
    }

    /// Puts `token` in the field and submits it.
    fn submit(form: &Entity<SignInForm>, token: &str, cx: &mut VisualTestContext) {
        form.update_in(cx, |form, window, cx| {
            form.token_input
                .update(cx, |input, cx| input.set_value(token, window, cx));
            form.submit_token(window, cx);
        });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn refuses_an_empty_token_without_signing_in(cx: &mut TestAppContext) {
        let (form, cx) = token_form(cx);

        submit(&form, "  ", cx);

        let (check, signing_in) = form.read_with(cx, |form, cx| {
            let session = form.session.read(cx);
            (form.token_check, session.state().is_signing_in())
        });
        assert_eq!((check, signing_in), (Some(TokenCheck::Empty), false));
    }

    #[gpui_kit::test]
    fn shakes_the_field_each_time_the_token_is_refused(cx: &mut TestAppContext) {
        let (form, cx) = token_form(cx);

        submit(&form, "pk_abc", cx);
        submit(&form, "pk_abcd", cx);

        assert_eq!(form.read_with(cx, |form, _| form.refusals), 2);
    }

    #[gpui_kit::test]
    fn forgets_what_was_wrong_once_the_token_changes(cx: &mut TestAppContext) {
        let (form, cx) = token_form(cx);
        submit(&form, "pk_abc", cx);

        cx.simulate_input("d");
        cx.run_until_parked();

        assert_eq!(form.read_with(cx, |form, _| form.token_check), None);
    }

    #[gpui_kit::test]
    fn going_back_leaves_the_refusal_behind(cx: &mut TestAppContext) {
        let (form, cx) = token_form(cx);
        submit(&form, "pk_abc", cx);

        form.update_in(cx, |form, window, cx| form.go_to(Step::Choose, window, cx));

        let shown = form.read_with(cx, |form, _| (form.step, form.token_check));
        assert_eq!(shown, (Step::Choose, None));
    }
}
