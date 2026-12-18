//! One choice of a preference: a preview of what it does over its name and a line about it, with
//! a round mark that fills in once it is the chosen one. It lifts under the pointer as a card of
//! the board does, and the chosen one wears the accent ring of a selected card.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, relative, rgb,
};

use crate::components::{PointerState, selected_ring};
use crate::theme::metrics::{RADIUS_CARD, resting_shadow};
use crate::theme::motion::ease_control;
use crate::theme::palette::colors;

/// How far the card rises under the pointer, in logical pixels.
const LIFT: f32 = 2.;
const MIN_WIDTH: f32 = 240.;
const PREVIEW_HEIGHT: f32 = 128.;
/// The width and the preview height of a compact card, for a preference with many choices that
/// read best on one row.
const COMPACT_MIN_WIDTH: f32 = 116.;
const COMPACT_PREVIEW_HEIGHT: f32 = 84.;
/// How far the preview lies inside the edge of the card, as a cover does.
const PREVIEW_INSET: f32 = 4.;
const PREVIEW_RADIUS: f32 = 9.;
const TITLE_SIZE: f32 = 14.;
const HINT_LINE_HEIGHT: f32 = 1.45;
const MARK_SIDE: f32 = 18.;
const MARK_EDGE: f32 = 1.5;
const CHECK_SIZE: f32 = 12.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub(super) struct ChoiceCard {
    id: ElementId,
    title: SharedString,
    hint: SharedString,
    preview: AnyElement,
    chosen: bool,
    compact: bool,
    on_click: Option<ClickHandler>,
}

impl ChoiceCard {
    pub(super) fn new(
        id: &'static str,
        title: &'static str,
        hint: &'static str,
        preview: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            hint: hint.into(),
            preview: preview.into_any_element(),
            chosen: false,
            compact: false,
            on_click: None,
        }
    }

    pub(super) fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// Narrower, with a shorter preview, so that many choices fit on one row.
    pub(super) fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub(super) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ChoiceCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pointer = PointerState::track(&self.id, window, cx);
        let hovered = pointer.hovered(cx);
        let raised = hovered && !pointer.pressed(cx);
        let lift = ease_control(
            (self.id.clone(), "lift"),
            f32::from(u8::from(raised)),
            window,
            cx,
        );
        let border_target: Hsla = rgb(if hovered {
            colors().border_strong
        } else {
            colors().border
        })
        .into();
        let border = ease_control((self.id.clone(), "border"), border_target, window, cx);
        let chosen = f32::from(u8::from(self.chosen));
        let ring = ease_control((self.id.clone(), "ring"), chosen, window, cx);
        let edge_target: Hsla = rgb(if self.chosen {
            colors().ink
        } else {
            colors().border_strong
        })
        .into();
        let edge = ease_control((self.id.clone(), "edge"), edge_target, window, cx);
        let (min_width, preview_height) = if self.compact {
            (COMPACT_MIN_WIDTH, COMPACT_PREVIEW_HEIGHT)
        } else {
            (MIN_WIDTH, PREVIEW_HEIGHT)
        };

        let preview = div()
            .relative()
            .flex_none()
            .m(px(PREVIEW_INSET))
            .h(px(preview_height))
            .rounded(px(PREVIEW_RADIUS))
            .overflow_hidden()
            .bg(rgb(colors().column))
            .child(self.preview);
        let label = h_flex()
            .items_start()
            .gap(px(12.))
            .px(px(14.))
            .pt(px(8.))
            .pb(px(14.))
            .child(text(self.title, self.hint))
            .child(mark(ring, edge));
        let card = pointer
            .attach(div().id(self.id))
            .relative()
            .top(px(-LIFT * lift))
            .flex_1()
            .min_w(px(min_width))
            .flex()
            .flex_col()
            .cursor_pointer()
            .bg(rgb(colors().surface))
            .border_1()
            .border_color(border)
            .rounded(px(RADIUS_CARD))
            .shadow(resting_shadow())
            .child(preview)
            .child(label)
            .children((ring > 0.).then(|| selected_ring(ring, RADIUS_CARD)));
        match self.on_click {
            Some(handler) => card.on_click(handler),
            None => card,
        }
    }
}

/// The name of the choice, and the line under it.
fn text(title: SharedString, hint: SharedString) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_color(rgb(colors().muted))
                .line_height(relative(HINT_LINE_HEIGHT))
                .child(hint),
        )
}

/// The round mark of the choice within its `edge`, filled in ink with a check as far as
/// `chosen` from 0 to 1.
fn mark(chosen: f32, edge: Hsla) -> Div {
    let ink: Hsla = rgb(colors().ink).into();
    div()
        .flex_none()
        .mt(px(1.))
        .size(px(MARK_SIDE))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border(px(MARK_EDGE))
        .border_color(edge)
        .bg(ink.opacity(chosen))
        .child(
            div()
                .opacity(chosen)
                .text_color(rgb(colors().on_ink))
                .child(Icon::new(IconName::Check).size(px(CHECK_SIZE))),
        )
}
