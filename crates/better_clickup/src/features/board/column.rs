//! A column of the Board view: one Status, its colour, name and Task count, over its cards,
//! which scroll on their own.

use clickup::{Status, Task};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb,
};

use super::card::TaskCard;
use crate::format::status_label;
use crate::theme::metrics::{COLUMN_WIDTH, RADIUS_PANEL};
use crate::theme::palette::{COLUMN, INK, STATUS_FALLBACK, SURFACE};
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

/// The padding of the column around its header and its cards.
const PADDING: f32 = 8.;
const DOT_SIDE: f32 = 8.;

#[derive(IntoElement)]
pub struct StatusColumn {
    id: ElementId,
    label: SharedString,
    color: Hsla,
    cards: Vec<TaskCard>,
}

impl StatusColumn {
    pub fn new(status: &Status, tasks: &[&Task]) -> Self {
        let color = status
            .color
            .as_deref()
            .and_then(|color| Rgba::try_from(color).ok())
            .unwrap_or_else(|| rgb(STATUS_FALLBACK));
        Self {
            id: SharedString::from(format!("status-column-{}", status.name)).into(),
            label: status_label(&status.name).into(),
            color: color.into(),
            cards: tasks
                .iter()
                .map(|task| TaskCard::new(task, status.is_done()))
                .collect(),
        }
    }

    /// The colour dot, the name of the Status and how many Tasks are at it.
    fn header(&self) -> Div {
        let count = div()
            .flex_none()
            .px(px(8.))
            .py(px(1.))
            .rounded_full()
            .bg(rgb(SURFACE))
            .display_font()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(SMALL_TEXT_SIZE))
            .child(self.cards.len().to_string());
        h_flex()
            .items_center()
            .gap(px(8.))
            .mx(px(PADDING))
            .pt(px(4.))
            .pr(px(4.))
            .pb(px(2.))
            .pl(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(INK))
            .child(
                div()
                    .flex_none()
                    .size(px(DOT_SIDE))
                    .rounded_full()
                    .bg(self.color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.label.clone()),
            )
            .child(count)
    }
}

impl RenderOnce for StatusColumn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let header = self.header();
        // The cards scroll across the whole width of the column, so that neither their shadow
        // nor their lift is clipped at the edges of the scrolling area.
        let cards = div()
            .id((self.id, "cards"))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .child(
                v_flex()
                    .gap(px(PADDING))
                    .px(px(PADDING))
                    .pt(px(2.))
                    .pb(px(PADDING))
                    .children(self.cards),
            );
        v_flex()
            .flex_none()
            .w(px(COLUMN_WIDTH))
            .max_h_full()
            .pt(px(PADDING))
            .gap(px(PADDING - 2.))
            .bg(rgb(COLUMN))
            .rounded(px(RADIUS_PANEL))
            .child(header)
            .child(cards)
    }
}
