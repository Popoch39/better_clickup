//! The two fields at the top of the date picker, the start and the due date: the one being set
//! glows in the accent, each says its date or invites one, and a cross clears it.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    App, BoxShadow, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, rgb,
};
use jiff::civil::Date;

use super::day_range::DateSlot;
use super::labels::field_label;
use super::month::day_key;
use super::panel::{DatesPanel, PanelState};
use crate::components::{CloseButton, PointerState};
use crate::theme::metrics::RADIUS_CONTROL;
use crate::theme::motion::{ease_control, fade_in};
use crate::theme::palette::colors;
use crate::theme::typography::Typography as _;

const SLOT_HEIGHT: f32 = 46.;
const SLOTS_PADDING: f32 = 12.;
/// The row of the fields, padding included.
pub const SLOTS_HEIGHT: f32 = SLOT_HEIGHT + 2. * SLOTS_PADDING;
const LABEL_SIZE: f32 = 11.;
const VALUE_SIZE: f32 = 14.;
const CLEAR_SIDE: f32 = 22.;
const CLEAR_ICON_SIZE: f32 = 12.;
const ARROW_SIZE: f32 = 14.;
/// The accent glow around the field being set: this wide, this strong.
const GLOW_WIDTH: f32 = 3.;
const GLOW_OPACITY: f32 = 0.15;

/// The start and the due date side by side, an arrow between.
pub(super) fn slots(state: &PanelState, panel: &Entity<DatesPanel>) -> Div {
    let arrow = Icon::new(IconName::ArrowRight)
        .size(px(ARROW_SIZE))
        .text_color(rgb(colors().muted));
    h_flex()
        .flex_none()
        .h(px(SLOTS_HEIGHT))
        .px(px(SLOTS_PADDING))
        .gap(px(8.))
        .items_center()
        .child(SlotField::new(DateSlot::Start, state, panel))
        .child(arrow)
        .child(SlotField::new(DateSlot::Due, state, panel))
}

#[derive(IntoElement)]
struct SlotField {
    slot: DateSlot,
    day: Option<Date>,
    today: Date,
    /// Whether this is the date being set.
    active: bool,
    panel: Entity<DatesPanel>,
}

impl SlotField {
    fn new(slot: DateSlot, state: &PanelState, panel: &Entity<DatesPanel>) -> Self {
        Self {
            slot,
            day: state.range.get(slot),
            today: state.today,
            active: state.slot == slot,
            panel: panel.clone(),
        }
    }

    fn id(&self) -> ElementId {
        match self.slot {
            DateSlot::Start => "date-slot-start".into(),
            DateSlot::Due => "date-slot-due".into(),
        }
    }

    /// The name of the field, small above its value.
    fn name(&self) -> &'static str {
        match self.slot {
            DateSlot::Start => "Start",
            DateSlot::Due => "Due",
        }
    }

    /// The date, or an invitation to pick one, faded in as it changes.
    fn value(&self) -> impl IntoElement {
        let key = self.day.map_or(0, day_key);
        let value = match self.day {
            Some(day) => div()
                .display_font()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(VALUE_SIZE))
                .child(SharedString::from(field_label(day, self.today))),
            None => div()
                .text_color(rgb(colors().muted))
                .child(match self.slot {
                    DateSlot::Start => "Add a start",
                    DateSlot::Due => "Add a due date",
                }),
        };
        fade_in(
            value.truncate(),
            ElementId::NamedInteger(format!("{}-value", self.id()).into(), key),
        )
    }

    /// The cross that clears the date, while there is one.
    fn clear_button(&self) -> Option<CloseButton> {
        self.day?;
        let (panel, slot) = (self.panel.clone(), self.slot);
        let button = CloseButton::new(
            ElementId::Name(format!("{}-clear", self.id()).into()),
            px(CLEAR_SIDE),
            px(CLEAR_ICON_SIZE),
        )
        .foreground(rgb(colors().muted))
        .on_click(move |_, _, cx| panel.update(cx, |panel, cx| panel.clear(slot, cx)));
        Some(button)
    }
}

impl RenderOnce for SlotField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id();
        let pointer = PointerState::track(&id, window, cx);
        let frame = Frame::target(self.active, pointer.hovered(cx));
        let fill = ease_control((id.clone(), "fill"), frame.fill, window, cx);
        let edge = ease_control((id.clone(), "edge"), frame.edge, window, cx);
        let glow = ease_control((id.clone(), "glow"), frame.glow, window, cx);
        let accent: Hsla = rgb(colors().accent).into();
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(1.))
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(colors().muted))
                    .child(self.name()),
            )
            .child(self.value());
        let (panel, slot) = (self.panel.clone(), self.slot);
        let clear = self.clear_button();
        pointer
            .attach(div().id(id))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(4.))
            .h(px(SLOT_HEIGHT))
            .pl(px(12.))
            .pr(px(6.))
            .rounded(px(RADIUS_CONTROL))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .shadow(vec![
                BoxShadow::new(px(0.), px(0.), accent.opacity(GLOW_OPACITY * glow))
                    .spread_radius(px(GLOW_WIDTH)),
            ])
            .cursor_pointer()
            .on_click(move |_, _, cx| panel.update(cx, |panel, cx| panel.set_slot(slot, cx)))
            .child(text)
            .children(clear)
    }
}

/// What a field eases towards, as a text field of the design does: white with an accent edge and
/// glow while it is set, a grey well otherwise, its edge darker under the pointer.
struct Frame {
    fill: Hsla,
    edge: Hsla,
    glow: f32,
}

impl Frame {
    fn target(active: bool, hovered: bool) -> Self {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        match (active, hovered) {
            (true, _) => Self {
                fill: color(colors().surface),
                edge: color(colors().accent),
                glow: 1.,
            },
            (false, true) => Self {
                fill: color(colors().background),
                edge: color(colors().border_strong),
                glow: 0.,
            },
            (false, false) => Self {
                fill: color(colors().background),
                edge: color(colors().border),
                glow: 0.,
            },
        }
    }
}
