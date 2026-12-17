//! The first stage: continue through ClickUp in the browser, or use a Personal API Token instead.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    Context, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div, px, rgb,
};

use super::{BUTTON_HEIGHT, MAIN_BUTTON_HEIGHT, heading, step};
use crate::components::{Button, ButtonKind, ClickUpMark};
use crate::features::sign_in::form::SignInForm;
use crate::features::sign_in::stage::Step;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const MARK_SIDE: f32 = 20.;
/// How far the chevron of the ClickUp mark lifts under the pointer.
const MARK_LIFT: f32 = 1.5;
const ICON_SIZE: f32 = 16.;
const CONTROL_GAP: f32 = 10.;
const SEPARATOR_GAP: f32 = 12.;

/// The stage, with why the last sign-in through ClickUp failed, when it did.
pub(in crate::features::sign_in) fn choose_step(
    failure: Option<SharedString>,
    cx: &Context<SignInForm>,
) -> Div {
    step()
        .child(heading(
            "Sign in",
            "Connect your ClickUp account to open your Workspaces.",
        ))
        .child(oauth_section(failure, cx))
        .child(or_separator())
        .child(token_button(cx))
}

/// The button that signs in through ClickUp, and what it does, or why it failed.
fn oauth_section(failure: Option<SharedString>, cx: &Context<SignInForm>) -> Div {
    let button = Button::new(
        "sign-in-with-oauth",
        ButtonKind::Ink,
        "Continue with ClickUp",
    )
    .height(MAIN_BUTTON_HEIGHT)
    .leading(|hover| ClickUpMark::new(MARK_SIDE).lift(MARK_LIFT * hover))
    .on_click(cx.listener(|form, _, _, cx| form.sign_in_with_oauth(cx)));
    let note = match failure {
        Some(failure) => fade_in(
            note().text_color(rgb(colors().danger)).child(failure),
            "sign-in-failure",
        )
        .into_any_element(),
        None => note()
            .child("Opens ClickUp in your browser.")
            .into_any_element(),
    };
    v_flex().gap(px(CONTROL_GAP)).child(button).child(note)
}

fn note() -> Div {
    div()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .text_center()
}

/// The button that goes to the token field.
fn token_button(cx: &Context<SignInForm>) -> Button {
    Button::new(
        "use-personal-api-token",
        ButtonKind::Outline,
        "Use a Personal API Token",
    )
    .height(BUTTON_HEIGHT)
    .leading(|_| Icon::new(IconName::KeyRound).size(px(ICON_SIZE)))
    .on_click(cx.listener(|form, _, window, cx| form.go_to(Step::Token, window, cx)))
}

/// A rule on each side of "or", between the two ways to sign in.
fn or_separator() -> Div {
    let rule = || div().flex_1().h(px(1.)).bg(rgb(colors().border_soft));
    h_flex()
        .items_center()
        .gap(px(SEPARATOR_GAP))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().unassigned))
        .child(rule())
        .child("or")
        .child(rule())
}
