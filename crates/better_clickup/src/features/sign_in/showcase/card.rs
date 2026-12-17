//! A card of the sample board: a white card on ink that lifts under the pointer.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, BoxShadow, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, Window, div, px, relative, rgb,
};

use super::sample_board::SampleCard;
use crate::components::PointerState;
use crate::theme::metrics::RADIUS_CARD;
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

const PADDING: f32 = 12.;
const GAP: f32 = 10.;
const NAME_SIZE: f32 = 13.;
const NAME_LINE_HEIGHT: f32 = 1.35;
const META_SIZE: f32 = 11.;
const AVATAR_SIDE: f32 = 18.;
/// How far the card lifts under the pointer, and the shadow it lifts onto.
const LIFT: f32 = 3.;
const LIFT_SHADOW_OPACITY: f32 = 0.35;

#[derive(IntoElement)]
pub(super) struct ShowcaseCard {
    id: ElementId,
    card: &'static SampleCard,
}

impl ShowcaseCard {
    pub(super) fn new(card: &'static SampleCard) -> Self {
        Self {
            id: ElementId::Name(card.name.into()),
            card,
        }
    }
}

impl RenderOnce for ShowcaseCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let target = f32::from(u8::from(pointer.hovered(cx)));
        let lift = ease_control((self.id.clone(), "lift"), target, window, cx);
        let meta = h_flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(META_SIZE))
            .text_color(rgb(colors().muted))
            .child(
                div()
                    .flex_none()
                    .size(px(AVATAR_SIDE))
                    .rounded_full()
                    .bg(rgb((self.card.avatar)(colors()))),
            )
            .child(self.card.due);
        pointer
            .attach(div().id(self.id))
            .relative()
            .top(px(-LIFT * lift))
            .child(
                v_flex()
                    .gap(px(GAP))
                    .p(px(PADDING))
                    .rounded(px(RADIUS_CARD))
                    .bg(rgb(colors().surface))
                    .text_color(rgb(colors().ink))
                    .shadow(lift_shadow(lift))
                    .child(
                        div()
                            .text_size(px(NAME_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(relative(NAME_LINE_HEIGHT))
                            .child(self.card.name),
                    )
                    .child(meta),
            )
    }
}

/// The shadow under a card lifted `lift` of the way, from none at 0.
fn lift_shadow(lift: f32) -> Vec<BoxShadow> {
    if lift <= 0. {
        return Vec::new();
    }
    let shadow: Hsla = rgb(colors().shadow).into();
    vec![
        BoxShadow::new(px(0.), px(10.), shadow.opacity(LIFT_SHADOW_OPACITY * lift))
            .blur_radius(px(24.)),
    ]
}
