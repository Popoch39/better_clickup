//! The stage while a sign-in runs: the app reaching for ClickUp, what the user has left to do, and
//! the way out.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{Context, Div, ParentElement as _, Styled as _, div, px, rgb};

use super::{BUTTON_HEIGHT, heading, step};
use crate::components::{Button, ButtonKind, ClickUpMark, LogoLoader};
use crate::features::sign_in::form::SignInForm;
use crate::features::sign_in::pop::pop_in;
use crate::theme::palette::colors;

/// The side of the tile of ClickUp, and of its mark in it.
const TILE_SIDE: f32 = 48.;
const TILE_RADIUS: f32 = 14.;
const MARK_SIDE: f32 = 24.;
/// The height of the mark of the app, which runs as the loader.
const LOADER_HEIGHT: f32 = 40.;
/// How far the baseline of the loader runs on to the tile of ClickUp.
const LINK_WIDTH: f32 = 20.;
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

/// The loader of the app, its baseline running on to the mark of ClickUp, which pops in.
fn connecting() -> Div {
    let clickup = pop_in("sign-in-clickup-tile", TILE_SIDE, |scale| {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(TILE_SIDE * scale))
            .rounded(px(TILE_RADIUS * scale))
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(rgb(colors().border))
            .child(ClickUpMark::new(MARK_SIDE * scale))
    });
    let link = div()
        .flex_none()
        .w(px(LINK_WIDTH))
        .h(px(1.))
        .bg(rgb(colors().border_strong));
    // Bottoms aligned: the link carries on the baseline of the loader to the foot of the tile.
    h_flex()
        .items_end()
        .child(LogoLoader::new(LOADER_HEIGHT))
        .child(link)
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
        .text_color(rgb(colors().text_secondary))
        .on_click(cx.listener(|form, _, _, cx| form.cancel(cx)));
    h_flex()
        .flex_wrap()
        .gap(px(BUTTONS_GAP))
        .children(open_again)
        .child(cancel)
}
