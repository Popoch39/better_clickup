//! The stage where the user pastes a Personal API Token: where to find one, the field, what is
//! wrong with what it holds, and the button that signs in with it. The field shakes each time the
//! token is refused.

use std::ops::Range;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{
    Animation, AnimationExt as _, Context, Div, Entity, FontWeight, HighlightStyle, IntoElement,
    ParentElement as _, SharedString, Styled as _, StyledText, div, px, relative, rgb,
};

use super::{BUTTON_HEIGHT, heading, step};
use crate::components::{Button, ButtonKind, TextField};
use crate::features::sign_in::form::SignInForm;
use crate::features::sign_in::shake::shake_offset;
use crate::features::sign_in::stage::Step;
use crate::features::sign_in::token_check::TOKEN_PREFIX;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const BACK_HEIGHT: f32 = 32.;
const BACK_ICON_SIZE: f32 = 16.;
const FIELD_GAP: f32 = 6.;
const MESSAGE_LINE_HEIGHT: f32 = 1.5;
const SHAKE: Duration = Duration::from_millis(320);

/// What the line under the field says.
pub(in crate::features::sign_in) enum TokenMessage {
    /// What happens to the token: nothing is wrong.
    Hint,
    /// Why the token was refused.
    Refused(SharedString),
}

/// What the stage shows.
pub(in crate::features::sign_in) struct TokenStep<'a> {
    pub(in crate::features::sign_in) input: &'a Entity<InputState>,
    pub(in crate::features::sign_in) message: TokenMessage,
    /// How many times the token was refused: each one shakes the field again.
    pub(in crate::features::sign_in) refusals: usize,
}

pub(in crate::features::sign_in) fn token_step(
    shown: TokenStep<'_>,
    cx: &Context<SignInForm>,
) -> Div {
    let refused = matches!(shown.message, TokenMessage::Refused(_));
    step()
        .child(div().child(back_button(cx)))
        .child(heading("Paste your token", where_to_find_it()))
        .child(field(shown.input, refused, shown.refusals).child(message(shown.message)))
        .child(
            Button::new("sign-in-with-token", ButtonKind::Accent, "Sign in")
                .height(BUTTON_HEIGHT)
                .on_click(cx.listener(|form, _, window, cx| form.submit_token(window, cx))),
        )
}

/// The way back to the first stage, flush with the text.
fn back_button(cx: &Context<SignInForm>) -> impl IntoElement {
    let button = Button::new("sign-in-back", ButtonKind::Ghost, "Back")
        .height(BACK_HEIGHT)
        .hug()
        .text_color(rgb(colors().muted))
        .leading(|_| Icon::new(IconName::ChevronLeft).size(px(BACK_ICON_SIZE)))
        .on_click(cx.listener(|form, _, window, cx| form.go_to(Step::Choose, window, cx)));
    div().ml(px(-16.)).child(button)
}

/// Where the token is in ClickUp, its prefix set as code.
fn where_to_find_it() -> StyledText {
    const BEFORE: &str = "In ClickUp, open Settings \u{203A} Apps and generate a Personal API Token. It starts with ";
    let text = format!("{BEFORE}{TOKEN_PREFIX}.");
    let code: Range<usize> = BEFORE.len()..BEFORE.len() + TOKEN_PREFIX.len();
    let code_style = HighlightStyle {
        background_color: Some(rgb(colors().background).into()),
        font_weight: Some(FontWeight::MEDIUM),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights([(code, code_style)])
}

/// The label and the field, shaken from side to side after each refusal.
fn field(input: &Entity<InputState>, refused: bool, refusals: usize) -> Div {
    let label = div()
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(colors().text_secondary))
        .child("Personal API Token");
    let field = div().child(TextField::new("token-field", input).invalid(refused));
    let field = if refusals == 0 {
        field.into_any_element()
    } else {
        field
            .with_animation(
                ("token-shake", refusals),
                Animation::new(SHAKE),
                |field, delta| field.relative().left(px(shake_offset(delta))),
            )
            .into_any_element()
    };
    v_flex().gap(px(FIELD_GAP)).child(label).child(field)
}

/// The line under the field: what happens to the token, or why it was refused.
fn message(message: TokenMessage) -> Div {
    let line = div()
        .min_h(px(18.))
        .text_size(px(SMALL_TEXT_SIZE))
        .line_height(relative(MESSAGE_LINE_HEIGHT));
    match message {
        TokenMessage::Hint => line
            .text_color(rgb(colors().muted))
            .child("Kept as long as you stay signed in."),
        TokenMessage::Refused(reason) => line.text_color(rgb(colors().danger)).child(reason),
    }
}
