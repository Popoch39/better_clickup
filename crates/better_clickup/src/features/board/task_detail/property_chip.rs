//! The chip a property of a Task shows its value in, and which opens a menu to change it: the
//! Spatial Status chip, a pill with a thin edge and a chevron that fills in under the pointer and
//! stays filled while its menu is open.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{ElementId, FontWeight, Styled as _, px, rgb};

use crate::components::HoverSurface;
use crate::theme::palette::colors;

pub const CHIP_HEIGHT: f32 = 30.;
const CHEVRON_SIZE: f32 = 14.;

/// An empty chip, laid out as a row for its value, then [`chevron`].
pub fn property_chip(id: impl Into<ElementId>) -> HoverSurface {
    HoverSurface::new(id, px(CHIP_HEIGHT / 2.))
        .foreground(rgb(colors().ink))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .h(px(CHIP_HEIGHT))
        .pl(px(10.))
        .pr(px(8.))
        .rounded_full()
        .border_1()
        .border_color(rgb(colors().border))
        .font_weight(FontWeight::MEDIUM)
}

/// The chevron that ends a chip, which tells that it opens a menu.
pub fn chevron() -> Icon {
    Icon::new(IconName::ChevronDown)
        .size(px(CHEVRON_SIZE))
        .text_color(rgb(colors().muted))
}
