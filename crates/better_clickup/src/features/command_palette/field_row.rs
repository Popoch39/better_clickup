//! The top of the Command palette: the field the query is typed in, between a search icon and
//! the hint of the key that closes the palette.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{Div, Entity, ParentElement as _, Styled as _, div, px, rgb};

use crate::components::KeyCap;
use crate::theme::palette::colors;

const HEIGHT: f32 = 60.;
const ICON_SIZE: f32 = 20.;
const QUERY_SIZE: f32 = 16.;
/// The line of the query, and the field around it: gpui-kit sizes both for its own text.
const QUERY_LINE_HEIGHT: f32 = 24.;
const FIELD_HEIGHT: f32 = 36.;

pub(super) fn field_row(query_input: &Entity<InputState>) -> Div {
    // gpui-kit draws the text and the caret; the row around it is the palette's.
    let field = Input::new(query_input)
        .appearance(false)
        .p_0()
        .h(px(FIELD_HEIGHT))
        .text_size(px(QUERY_SIZE))
        .line_height(px(QUERY_LINE_HEIGHT));
    h_flex()
        .flex_none()
        .h(px(HEIGHT))
        .px(px(16.))
        .gap(px(12.))
        .text_color(rgb(colors().text_secondary))
        .child(Icon::new(IconName::Search).size(px(ICON_SIZE)))
        .child(div().flex_1().min_w_0().child(field))
        .child(KeyCap::new("esc"))
}
