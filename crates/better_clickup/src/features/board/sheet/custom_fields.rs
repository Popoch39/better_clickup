//! The Custom Fields of the Task in the sheet, as the Spatial design lays them: a grid of tiles
//! sunk into the sheet, each the name of a field over the value the Task holds in it, read only.
//! An empty field says so, unless the board hides empty fields.

use clickup::{CustomField, Task};
use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, Div, ElementId, FontWeight, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div, px, rgb,
};
use jiff::civil::Date;

use super::sections::heading;
use crate::features::board::task_detail::field_value;
use crate::theme::motion::fade_in;
use crate::theme::palette::colors;
use crate::theme::typography::{SMALL_TEXT_SIZE, Typography as _};

const COLUMNS: u16 = 3;
const TILE_GAP: f32 = 8.;
const TILE_RADIUS: f32 = 12.;
const TILE_PADDING: f32 = 12.;
const VALUE_SIZE: f32 = 15.;

/// The Custom Fields of `task` under their title, as they read on `today`, those it holds
/// nothing in left out when `hides_empty`; nothing when no field is left.
pub(super) fn custom_fields_section(task: &Task, hides_empty: bool, today: Date) -> Option<Div> {
    let fields: Vec<&CustomField> = task
        .custom_fields
        .iter()
        .filter(|field| !(hides_empty && field.value.is_none()))
        .collect();
    if fields.is_empty() {
        return None;
    }
    let tiles = div()
        .grid()
        .grid_cols(COLUMNS)
        .gap(px(TILE_GAP))
        .children(fields.into_iter().map(|field| tile(field, today)));
    let tiles = fade_in(
        tiles,
        ElementId::NamedInteger("task-custom-fields".into(), u64::from(hides_empty)),
    );
    Some(
        v_flex()
            .gap(px(10.))
            .child(heading("Custom fields"))
            .child(tiles),
    )
}

/// The tile of `field`: its name over its value.
fn tile(field: &CustomField, today: Date) -> Div {
    let name = div()
        .min_w_0()
        .truncate()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(SharedString::from(field.name.clone()));
    let value: AnyElement = match &field.value {
        Some(value) => field_value(value, today),
        None => div()
            .text_color(rgb(colors().muted))
            .child("Empty")
            .into_any_element(),
    };
    let value = div()
        .min_w_0()
        .title_font()
        .text_size(px(VALUE_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(value);
    v_flex()
        .min_w_0()
        .gap(px(6.))
        .p(px(TILE_PADDING))
        .rounded(px(TILE_RADIUS))
        .bg(rgb(colors().well))
        .child(name)
        .child(value)
}
