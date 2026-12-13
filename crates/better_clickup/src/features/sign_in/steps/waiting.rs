//! The stage while a sign-in runs: the app reaching for ClickUp, what the user has left to do, and
//! the way out.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{Context, Div, ParentElement as _, Styled as _, div, px, rgb};

use super::{BUTTON_HEIGHT, heading, step};
use crate::components::{AppLogo, Button, ButtonKind, ClickUpMark};
use crate::features::sign_in::flow_dots::flow_dots;
use crate::features::sign_in::form::SignInForm;
use crate::features::sign_in::pop::pop_in;
use crate::theme::palette::{BORDER, SURFACE, TEXT_SECONDARY};

/// The side of the marks of the app and of ClickUp, and of the ClickUp mark in its tile.
const TILE_SIDE: f32 = 48.;
const TILE_RADIUS: f32 = 14.;
const MARK_SIDE: f32 = 24.;
const ILLUSTRATION_GAP: f32 = 12.;
const ICON_SIZE: f32 = 16.;
const BUTTONS_GAP: f32 = 8.;

/// What the sign-in under way waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::features::sign_in) enum Waiting {
    /// The user authorizing the OAuth App in the browser.
    Browser,
    /// ClickUp telling whose the Personal API Token is.
    TokenCheck,
}

pub(in crate::features::sign_in) fn waiting_step(
    waiting: Waiting,
    cx: &Context<SignInForm>,
) -> Div {
    let (title, body) = match waiting {
        Waiting::Browser => (
            "Finish in your browser",
            "Authorize Better ClickUp on the ClickUp page that just opened. This window moves on \
             by itself once you have.",
        ),
        Waiting::TokenCheck => (
            "Checking your token",
            "Asking ClickUp who this token belongs to.",
        ),
    };
    step()
        .child(connecting())
        .child(heading(title, body))
        .child(buttons(waiting, cx))
}

/// The mark of the app, dots flowing to the right, and the mark of ClickUp popping in.
fn connecting() -> Div {
    let clickup = pop_in("sign-in-clickup-tile", TILE_SIDE, |scale| {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(TILE_SIDE * scale))
            .rounded(px(TILE_RADIUS * scale))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .child(ClickUpMark::new(MARK_SIDE * scale))
    });
    h_flex()
        .items_center()
        .gap(px(ILLUSTRATION_GAP))
        .child(
            AppLogo::new()
                .side(TILE_SIDE)
                .strike_in("sign-in-waiting-logo", Duration::ZERO),
        )
        .child(flow_dots())
        .child(clickup)
}

/// Opening the page again, for a browser sign-in, and cancelling.
fn buttons(waiting: Waiting, cx: &Context<SignInForm>) -> Div {
    let open_again = (waiting == Waiting::Browser).then(|| {
        Button::new(
            "open-sign-in-page-again",
            ButtonKind::Outline,
            "Open the page again",
        )
        .height(BUTTON_HEIGHT)
        .hug()
        .leading(|_| Icon::new(IconName::ArrowUpRight).size(px(ICON_SIZE)))
        .on_click(cx.listener(|form, _, _, cx| form.open_oauth_page_again(cx)))
    });
    let cancel = Button::new("cancel-sign-in", ButtonKind::Ghost, "Cancel")
        .height(BUTTON_HEIGHT)
        .hug()
        .text_color(rgb(TEXT_SECONDARY))
        .on_click(cx.listener(|form, _, _, cx| form.cancel(cx)));
    h_flex()
        .flex_wrap()
        .gap(px(BUTTONS_GAP))
        .children(open_again)
        .child(cancel)
}
