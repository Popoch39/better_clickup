//! What happened to a Task on one day, under a divider that names the day: a pill between two
//! hairlines, as ClickUp splits its activity. A click on the pill folds the day away, its chevron
//! turning, and another brings it back.

use std::f32::consts::FRAC_PI_2;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FontWeight, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, px, radians, rgb,
};

use crate::components::{Collapse, HoverSurface};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const PILL_HEIGHT: f32 = 26.;
const CHEVRON_SIZE: f32 = 14.;
/// The space above and under the divider.
const DIVIDER_SPACE: f32 = 8.;

#[derive(IntoElement)]
pub(super) struct DayGroup {
    id: ElementId,
    /// "Today", "Yesterday", "Dec 17".
    label: SharedString,
    entries: Vec<AnyElement>,
}

impl DayGroup {
    /// `entries` under the divider named `label`. `id` names the day across frames, unique
    /// among the days: it keeps whether the day is folded.
    pub(super) fn new(id: ElementId, label: SharedString, entries: Vec<AnyElement>) -> Self {
        Self { id, label, entries }
    }

    fn child_id(&self, name: &'static str) -> ElementId {
        ElementId::NamedChild(self.id.clone().into(), name.into())
    }
}

impl RenderOnce for DayGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let folded = window.use_keyed_state(self.child_id("folded"), cx, |_, _| false);
        let target = if *folded.read(cx) { 1. } else { 0. };
        let progress = ease_control((self.id.clone(), "fold"), target, window, cx);
        let toggle = divider(self.child_id("toggle"), self.label, progress, folded);
        let entries_id = ElementId::NamedChild(self.id.into(), "entries".into());
        let entries = v_flex().opacity(1. - progress).children(self.entries);
        // Unfolded, the day takes the height of what it holds as that grows; only a folding day
        // keeps the height it had.
        let entries = if progress > 0. {
            Collapse::new(entries_id, entries)
                .folded(progress)
                .into_any_element()
        } else {
            entries.into_any_element()
        };
        v_flex().child(toggle).child(entries)
    }
}

/// The pill that names the day between two hairlines, its chevron turned as far as the day is
/// `folded_by`. A click on it folds the day away or back.
fn divider(id: ElementId, label: SharedString, folded_by: f32, folded: Entity<bool>) -> Div {
    let chevron = Icon::new(IconName::ChevronDown)
        .size(px(CHEVRON_SIZE))
        .text_color(rgb(colors().muted))
        .rotate(radians(-FRAC_PI_2 * folded_by));
    let pill = HoverSurface::new(id, px(PILL_HEIGHT / 2.))
        .resting(rgb(colors().surface))
        .foreground(rgb(colors().text_secondary))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .h(px(PILL_HEIGHT))
        .pl(px(10.))
        .pr(px(6.))
        // The surface rounds only its fill: its border needs the rounding too.
        .rounded(px(PILL_HEIGHT / 2.))
        .border_1()
        .border_color(rgb(colors().border))
        .text_size(px(SMALL_TEXT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, _, cx| {
            folded.update(cx, |folded, cx| {
                *folded = !*folded;
                cx.notify();
            });
        })
        .child(label)
        .child(chevron);
    h_flex()
        .items_center()
        .gap(px(8.))
        .py(px(DIVIDER_SPACE))
        .child(hairline())
        .child(pill)
        .child(hairline())
}

fn hairline() -> Div {
    div().flex_1().h(px(1.)).bg(rgb(colors().border_soft))
}
