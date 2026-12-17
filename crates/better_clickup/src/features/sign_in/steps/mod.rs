//! The content of each stage of the sign-in form, with the title and the line under it they share.

mod choose;
mod signed_in;
mod token;
mod waiting;

use gpui_kit::component::v_flex;
use gpui_kit::{
    Div, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px, relative,
    rgb,
};

pub(super) use choose::choose_step;
pub(super) use signed_in::signed_in_step;
pub(super) use token::{TokenMessage, TokenStep, token_step};
pub(super) use waiting::{Waiting, waiting_step};

use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

const TITLE_SIZE: f32 = 32.;
const TITLE_LINE_HEIGHT: f32 = 1.15;
/// The line under the title, and the text of the form.
const BODY_SIZE: f32 = 14.;
const BODY_LINE_HEIGHT: f32 = 1.5;
/// The space between the parts of a stage: its mark, its title, its controls.
const STEP_GAP: f32 = 24.;
/// The space between the title and the line under it.
const HEADING_GAP: f32 = 8.;
/// The height of the main button of a stage, and of the others.
const MAIN_BUTTON_HEIGHT: f32 = 48.;
const BUTTON_HEIGHT: f32 = 44.;

/// The column a stage stacks its parts in.
fn step() -> Div {
    v_flex().gap(px(STEP_GAP))
}

/// The title of a stage, with the line under it.
fn heading(title: impl Into<SharedString>, body: impl IntoElement) -> Div {
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(TITLE_LINE_HEIGHT))
        .child(title.into());
    v_flex()
        .gap(px(HEADING_GAP))
        .child(title)
        .child(body_text().child(body))
}

/// Text at the size of the form, muted.
fn body_text() -> Div {
    div()
        .text_size(px(BODY_SIZE))
        .line_height(relative(BODY_LINE_HEIGHT))
        .text_color(rgb(colors().muted))
}
