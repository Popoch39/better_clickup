//! The header of a group of the List view: the chevron that opens or closes it, the colour and
//! name of its Status, and how many Tasks it holds. It stays at the top of the rows while those
//! of its group scroll under it.

use std::f32::consts::FRAC_PI_2;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, px, radians, rgb,
};

use super::grid::GROUP_HEIGHT;
use crate::components::{ClickHandler, HoverSurface};
use crate::features::board::task_parts::status_dot;
use crate::theme::metrics::RADIUS_SMALL;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TOGGLE_HEIGHT: f32 = 30.;
const CHEVRON_SIZE: f32 = 14.;

#[derive(IntoElement)]
pub struct GroupHeader {
    id: ElementId,
    label: SharedString,
    color: Hsla,
    count: usize,
    /// How far the group is folded, from 0 (open) to 1 (closed), which turns the chevron.
    folded: f32,
    on_toggle: ClickHandler,
}

impl GroupHeader {
    /// The header of the group of the Status `status`, shown as `label` in `color`, which
    /// holds `count` Tasks. `id` tells it apart from the copy that stays at the top.
    pub fn new(
        id: impl Into<ElementId>,
        label: SharedString,
        color: Hsla,
        count: usize,
        folded: f32,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label,
            color,
            count,
            folded,
            on_toggle: Box::new(on_toggle),
        }
    }
}

impl RenderOnce for GroupHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let chevron = Icon::new(IconName::ChevronDown)
            .size(px(CHEVRON_SIZE))
            .text_color(rgb(colors().muted))
            .rotate(radians(-FRAC_PI_2 * self.folded));
        let count = div()
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(colors().muted))
            .child(self.count.to_string());
        let on_toggle = self.on_toggle;
        let toggle = HoverSurface::new(self.id, px(RADIUS_SMALL))
            .foreground(rgb(colors().ink))
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(TOGGLE_HEIGHT))
            .pl(px(6.))
            .pr(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .on_click(move |event, window, cx| on_toggle(event, window, cx))
            .child(chevron)
            .child(status_dot(self.color))
            .child(self.label)
            .child(count);
        h_flex()
            .flex_none()
            .w_full()
            .h(px(GROUP_HEIGHT))
            .items_end()
            .px(px(4.))
            .pb(px(4.))
            .bg(rgb(colors().surface))
            .child(toggle)
    }
}
