//! "Updated … ago" in the List header: how fresh the board is. While the List loads, the loader of
//! the app runs beside "Syncing". It turns into a warning once the Refresh has failed for a while,
//! which says so when ClickUp could not be reached. Clicking it loads the board again.

use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, px, rgb,
};

use super::state::{Board, Freshness};
use crate::components::{HoverSurface, LogoLoader};
use crate::theme::metrics::RADIUS_ROW;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::SMALL_TEXT_SIZE;

const HEIGHT: f32 = 28.;
const WARNING_SIGN_SIZE: f32 = 13.;
/// The height of the mark of the loader, as high as the text beside it.
const LOADER_HEIGHT: f32 = 12.;
const LOADER_GAP: f32 = 6.;
/// Names the label, for tests.
pub(super) const UPDATED_SELECTOR: &str = "board-updated";

#[derive(IntoElement)]
pub struct UpdatedLabel {
    board: Entity<Board>,
}

impl UpdatedLabel {
    pub fn new(board: &Entity<Board>) -> Self {
        Self {
            board: board.clone(),
        }
    }
}

impl RenderOnce for UpdatedLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let freshness = self.board.read(cx).freshness(Instant::now());
        let board = self.board;
        HoverSurface::new(UPDATED_SELECTOR, px(RADIUS_ROW))
            .debug_selector(|| UPDATED_SELECTOR.to_owned())
            .foreground(rgb(colors().muted))
            .flex()
            .items_center()
            .h(px(HEIGHT))
            .px(px(8.))
            .text_size(px(SMALL_TEXT_SIZE))
            .on_click(move |_, _, cx| board.update(cx, |board, cx| board.reload(cx)))
            .child(freshness_label(freshness))
    }
}

/// What the label says. A stale board fades into a warning: a sign and the text in the colour
/// of failures. Home says how fresh it is the same way.
pub(crate) fn freshness_label(freshness: Freshness) -> AnyElement {
    match freshness {
        Freshness::Loading => syncing(),
        Freshness::Updated { ago, stale: false } => {
            fade_in(div().child(format!("Updated {ago}")), "board-updated-fresh").into_any_element()
        }
        Freshness::Updated { ago, stale: true } => {
            warning(format!("Updated {ago}"), "board-updated-stale")
        }
        Freshness::Unreachable { ago } => warning(
            format!("ClickUp unreachable \u{b7} updated {ago}"),
            "board-updated-unreachable",
        ),
        Freshness::Never => "Reload".into_any_element(),
    }
}

/// The loader of the app beside "Syncing", which fades in.
fn syncing() -> AnyElement {
    fade_in(
        h_flex()
            .items_center()
            .gap(px(LOADER_GAP))
            .child(LogoLoader::new(LOADER_HEIGHT))
            .child("Syncing"),
        "board-syncing",
    )
    .into_any_element()
}

/// A warning that fades in: a sign and `text` in the colour of failures.
fn warning(text: String, id: &'static str) -> AnyElement {
    fade_in(
        h_flex()
            .items_center()
            .gap(px(5.))
            .text_color(rgb(colors().danger))
            .child(Icon::new(IconName::TriangleAlert).size(px(WARNING_SIGN_SIZE)))
            .child(text),
        id,
    )
    .into_any_element()
}
