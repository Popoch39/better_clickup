//! The Lists of the Folder page: their title, how many there are and the legend of the tiles,
//! over the grid of the tiles, or a word when the Folder has none.

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Div, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
    relative, rgb,
};

use super::digest::StatusGroup;
use super::tile::{ListTile, group_color};
use crate::components::EmptyState;
use crate::theme::metrics::SHELL_GAP;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const TITLE_SIZE: f32 = 18.;
const COUNT_SIZE: f32 = 12.;
const LEGEND_MARK_SIDE: f32 = 8.;

/// The section of the Lists, laid out in `columns` columns.
pub fn lists_section(tiles: &[Entity<ListTile>], columns: u16) -> Div {
    v_flex()
        .gap(px(10.))
        .child(heading(tiles.len()))
        .child(grid(tiles, columns))
}

fn heading(count: usize) -> Div {
    let title = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(relative(1.2))
        .text_color(rgb(colors().ink))
        .child("Lists");
    let count = div()
        .display_font()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(COUNT_SIZE))
        .px(px(8.))
        .py(px(1.))
        .rounded_full()
        .bg(rgb(colors().surface))
        .border_1()
        .border_color(rgb(colors().border))
        .child(count.to_string());
    h_flex()
        .flex_wrap()
        .items_center()
        .gap(px(10.))
        .pt(px(4.))
        .px(px(4.))
        .child(title)
        .child(count)
        .child(div().flex_1())
        .child(legend())
}

/// What the colours of the tiles mean: the groups of Statuses, and an overdue Task.
fn legend() -> Div {
    let groups = StatusGroup::ALL.map(|group| legend_entry(group_color(group), group.label()));
    h_flex()
        .flex_wrap()
        .items_center()
        .gap(px(14.))
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .children(groups)
        .child(legend_entry(colors().group_overdue, "Overdue"))
}

fn legend_entry(color: u32, label: &'static str) -> Div {
    h_flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .size(px(LEGEND_MARK_SIDE))
                .rounded(px(2.))
                .bg(rgb(color)),
        )
        .child(label)
}

/// The tiles, the first one twice as wide as the others. Each is cached: its frames, as it
/// eases under the pointer, draw it alone.
fn grid(tiles: &[Entity<ListTile>], columns: u16) -> AnyElement {
    if tiles.is_empty() {
        return EmptyState::new(
            IconName::Folder,
            "This Folder has no List",
            "Its Lists show here once it has some.",
        )
        .into_any_element();
    }
    div()
        .grid()
        .grid_cols(columns)
        .gap(px(SHELL_GAP))
        .children(
            tiles
                .iter()
                .enumerate()
                .map(|(place, tile)| tile.clone().cached(ListTile::layout(place, columns))),
        )
        .into_any_element()
}
