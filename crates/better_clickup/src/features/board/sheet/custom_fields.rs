//! The Custom Fields of the Task in the sheet, as the Spatial design lays them: a grid of tiles
//! sunk into the sheet, each the name of a field over the value the Task holds in it. A click on
//! the tile of a field this client changes opens its editor, as ClickUp does.
//! An empty field says so, unless the board hides empty fields: then it fades out and the others
//! glide into their places, and the section folds away when no field is left.

use clickup::{CustomField, Task};
use gpui_kit::base::Presence;
use gpui_kit::component::v_flex;
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, px, rgb,
};
use jiff::civil::Date;

use super::sections::{SECTION_GAP, heading};
use crate::components::{FlowCell, FlowGrid, HoverSurface};
use crate::features::board::state::Board;
use crate::features::board::task_detail::{FieldEditor, custom_field_value};
use crate::theme::motion::{SLOW, eased};
use crate::theme::palette::colors;
use crate::theme::typography::{TEXT_SIZE, Typography as _};

const COLUMNS: usize = 3;
const TILE_GAP: f32 = 8.;
const TILE_RADIUS: f32 = 12.;
const TILE_PADDING: f32 = 14.;
const NAME_HEIGHT: f32 = 18.;
const NAME_GAP: f32 = 6.;
/// As high as the avatars of a people field and the badges of options, with room around them.
const VALUE_HEIGHT: f32 = 30.;
const VALUE_SIZE: f32 = 17.;
/// Every tile is as high, so that the grid can glide them to their places.
const TILE_HEIGHT: f32 = TILE_PADDING * 2. + NAME_HEIGHT + NAME_GAP + VALUE_HEIGHT;
const HEADING_HEIGHT: f32 = 16.;
const HEADING_GAP: f32 = 10.;

/// The Custom Fields of a Task under their title. It lies a section gap under what comes before
/// it, a gap that folds away with it.
#[derive(IntoElement)]
pub(super) struct CustomFieldsSection {
    tiles: Vec<FlowCell>,
    /// Whether a field shows: when none does, the section folds away.
    any_shown: bool,
}

/// The Custom Fields of `task` of `board`, as they read on `today`, those it holds nothing in
/// leaving when `hides_empty`; nothing for a Task without any.
pub(super) fn custom_fields_section(
    task: &Task,
    board: &Entity<Board>,
    hides_empty: bool,
    today: Date,
) -> Option<CustomFieldsSection> {
    if task.custom_fields.is_empty() {
        return None;
    }
    let shown = |field: &CustomField| !(hides_empty && field.value.is_none());
    Some(CustomFieldsSection {
        any_shown: task.custom_fields.iter().any(shown),
        tiles: task
            .custom_fields
            .iter()
            .map(|field| {
                FlowCell::new(field.id.clone(), tile(task, board, field, today)).shown(shown(field))
            })
            .collect(),
    })
}

impl RenderOnce for CustomFieldsSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let presence = Presence::new("task-custom-fields", self.any_shown)
            .transition(eased(SLOW))
            .sample(window, cx);
        if !presence.should_render() {
            return v_flex();
        }
        let tiles = FlowGrid::new("task-custom-fields-grid", COLUMNS, TILE_HEIGHT)
            .gaps(TILE_GAP, TILE_GAP)
            .cells(self.tiles);
        v_flex().child(title_block(presence.progress)).child(tiles)
    }
}

/// The gap above the section and its title, folding away as `shown` goes from 1 to 0.
fn title_block(shown: f32) -> Div {
    let height = (SECTION_GAP + HEADING_HEIGHT + HEADING_GAP) * shown;
    v_flex()
        .flex_none()
        .h(px(height))
        .overflow_hidden()
        .justify_end()
        .opacity(shown)
        .child(
            heading("Custom fields")
                .flex_none()
                .h(px(HEADING_HEIGHT))
                .mb(px(HEADING_GAP)),
        )
}

/// The tile of `field` of `task`: its name over its value, which opens the editor of the field
/// when this client changes it.
fn tile(task: &Task, board: &Entity<Board>, field: &CustomField, today: Date) -> AnyElement {
    if !FieldEditor::edits(field) {
        return tile_surface(div(), field, today).into_any_element();
    }
    let id = SharedString::from(format!("task-field-{}", field.id));
    let surface = HoverSurface::new(id.clone(), px(TILE_RADIUS)).resting(rgb(colors().well));
    let surface = tile_surface(surface, field, today);
    FieldEditor::new(id, board, &task.id, field, surface)
        .map_or_else(|| div().into_any_element(), IntoElement::into_any_element)
}

/// `surface` laid out as a tile: the name of `field` over its value.
fn tile_surface<S: Styled + ParentElement>(surface: S, field: &CustomField, today: Date) -> S {
    let name = div()
        .flex_none()
        .h(px(NAME_HEIGHT))
        .min_w_0()
        .truncate()
        .text_size(px(TEXT_SIZE))
        .text_color(rgb(colors().muted))
        .child(SharedString::from(field.name.clone()));
    let value = div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(VALUE_HEIGHT))
        .min_w_0()
        .overflow_hidden()
        .title_font()
        .text_size(px(VALUE_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(custom_field_value(field, today));
    surface
        .flex()
        .flex_col()
        .size_full()
        .min_w_0()
        .gap(px(NAME_GAP))
        .p(px(TILE_PADDING))
        .rounded(px(TILE_RADIUS))
        .bg(rgb(colors().well))
        .child(name)
        .child(value)
}
