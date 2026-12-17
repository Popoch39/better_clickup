//! The stage once the Session is open, while the screen gives way to the shell: a check pops in.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, rgb};

use super::{heading, step};
use crate::features::sign_in::pop::pop_in;
use crate::theme::palette::colors;

const DISC_SIDE: f32 = 48.;
const CHECK_SIZE: f32 = 22.;

pub(in crate::features::sign_in) fn signed_in_step() -> Div {
    let check = pop_in("sign-in-check", DISC_SIDE, |scale| {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(DISC_SIDE * scale))
            .rounded_full()
            .bg(rgb(colors().success_soft))
            .text_color(rgb(colors().success))
            .child(Icon::new(IconName::Check).size(px(CHECK_SIZE * scale)))
    });
    step().child(check).child(heading(
        "You\u{2019}re signed in",
        "Opening your Workspaces\u{2026}",
    ))
}
