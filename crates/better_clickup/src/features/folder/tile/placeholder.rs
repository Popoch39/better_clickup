//! A tile while the board of its List loads, and once it failed to.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Div, FontWeight, ParentElement as _, SharedString, Styled as _, div, px, relative, rgb,
};

use super::parts::list_mark;
use crate::components::Skeleton;
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const MARK_SIDE: f32 = 26.;
const NAME_SIZE: f32 = 16.;

/// The shape of the tile to come: its heading, its count, its groups and its footer.
pub fn loading(hero: bool) -> Div {
    let groups = h_flex()
        .flex_1()
        .min_h_0()
        .gap(px(if hero { 8. } else { 10. }))
        .children((0..3).map(|_| skeleton_group(hero)));
    v_flex()
        .size_full()
        .gap(px(12.))
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(Skeleton::new().size(px(MARK_SIDE)).rounded(px(8.)))
                .child(
                    Skeleton::new()
                        .w(px(if hero { 160. } else { 112. }))
                        .h(px(14.)),
                ),
        )
        .child(Skeleton::new().w(px(84.)).h(px(18.)))
        .child(groups)
        .child(
            div()
                .pt(px(10.))
                .border_t_1()
                .border_color(rgb(colors().border_soft))
                .child(Skeleton::new().w(px(144.)).h(px(10.))),
        )
}

/// A group to come: a well on the hero, a bar over dots on the other tiles.
fn skeleton_group(hero: bool) -> Div {
    let group = v_flex().flex_1().min_w_0().gap(px(7.));
    if hero {
        group.child(Skeleton::new().size_full().rounded(px(RADIUS_CONTROL)))
    } else {
        group
            .child(Skeleton::new().w_full().h(px(3.)))
            .child(Skeleton::new().w(px(40.)).h(px(10.)))
    }
}

/// The tile of the List `name` whose board could not be read, and why.
pub fn failed(name: &str, message: SharedString) -> Div {
    let name = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(NAME_SIZE))
        .line_height(relative(1.2))
        .text_color(rgb(colors().ink))
        .child(name.to_owned());
    v_flex()
        .size_full()
        .gap(px(12.))
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(list_mark(MARK_SIDE, None))
                .child(name),
        )
        .child(
            v_flex()
                .flex_1()
                .justify_center()
                .gap(px(4.))
                .text_size(px(SMALL_TEXT_SIZE))
                .child(div().text_color(rgb(colors().danger)).child(message))
                .child(
                    div()
                        .text_color(rgb(colors().muted))
                        .child("Open its Board view to try again."),
                ),
        )
}
