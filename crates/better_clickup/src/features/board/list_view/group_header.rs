//! The header of a group of the List view: the box that checks all its Tasks for the bulk bar, the
//! chevron that opens or closes it, the colour and name of its Status, and how many Tasks it holds. It stays at the top of the rows while those
//! of its group scroll under it.

use std::f32::consts::FRAC_PI_2;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px, radians, rgb,
};

use super::grid::{COLUMN_GAP, GROUP_HEIGHT, ROW_PADDING};
use super::select_box::SelectBox;
use crate::components::{CheckMark, ClickHandler, HoverSurface, PointerState, status_dot};
use crate::features::board::state::GroupCheck;
use crate::features::board::task_count::TaskCount;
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
    count: TaskCount,
    /// How far the group is folded, from 0 (open) to 1 (closed), which turns the chevron.
    folded: f32,
    on_toggle: ClickHandler,
    /// How many of its Tasks are checked, and what its box does; none for a group of no Task.
    select: Option<(GroupCheck, ClickHandler)>,
}

impl GroupHeader {
    /// The header of the group of the Status `status`, shown as `label` in `color`, which
    /// holds `count` Tasks. `id` tells it apart from the copy that stays at the top.
    pub fn new(
        id: impl Into<ElementId>,
        label: SharedString,
        color: Hsla,
        count: TaskCount,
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
            select: None,
        }
    }

    /// Gives the header the box of its Tasks, `check` of which are checked, which runs
    /// `on_check`.
    pub fn select(
        mut self,
        check: GroupCheck,
        on_check: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.select = Some((check, Box::new(on_check)));
        self
    }
}

impl RenderOnce for GroupHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let row_id = ElementId::NamedChild(self.id.clone().into(), "row".into());
        let pointer = PointerState::track(&row_id, window, cx);
        let select = self.select.map(|(check, on_check)| {
            let mark = match check {
                GroupCheck::None => None,
                GroupCheck::Some => Some(CheckMark::Dash),
                GroupCheck::All => Some(CheckMark::Tick),
            };
            let select_id = ElementId::NamedChild(self.id.clone().into(), "select".into());
            let select = SelectBox::new(select_id, mark, move |event, window, cx| {
                on_check(event, window, cx)
            })
            .shown(pointer.hovered(cx));
            div()
                .flex()
                .items_center()
                .h(px(TOGGLE_HEIGHT))
                .child(select)
        });
        let chevron = Icon::new(IconName::ChevronDown)
            .size(px(CHEVRON_SIZE))
            .text_color(rgb(colors().muted))
            .rotate(radians(-FRAC_PI_2 * self.folded));
        // The Tasks kept stand out from the muted total while the Filter hides some.
        let kept_color = if self.count.hides_some() {
            colors().text_secondary
        } else {
            colors().muted
        };
        let count = div()
            .data_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(rgb(kept_color))
            .child(self.count);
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
        pointer
            .attach(h_flex().id(row_id))
            .flex_none()
            .w_full()
            .h(px(GROUP_HEIGHT))
            .items_end()
            .gap(px(COLUMN_GAP))
            .pl(px(ROW_PADDING))
            .pr(px(4.))
            .pb(px(4.))
            .bg(rgb(colors().surface))
            .children(select)
            .child(toggle)
    }
}
