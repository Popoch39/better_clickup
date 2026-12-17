//! The shapes of the Spatial design: corner radii and the shadow surfaces rest on.

use gpui_kit::{BoxShadow, Hsla, px, rgb};

use super::palette::colors;

/// Floating panels: the drawer of a Task, over the right of the Board view, and the Command
/// palette.
pub const RADIUS_DRAWER: f32 = 18.;
/// Panels: the sidebar, the List header, Status columns, the sign-in form.
pub const RADIUS_PANEL: f32 = 14.;
/// Cards and full-width buttons.
pub const RADIUS_CARD: f32 = 12.;
/// Fields and toolbar buttons.
pub const RADIUS_CONTROL: f32 = 10.;
/// Rows of the sidebar tree.
pub const RADIUS_ROW: f32 = 9.;
/// Small buttons inside a row or a group header, such as those of the List view.
pub const RADIUS_SMALL: f32 = 8.;

/// The rail of the shell, down the left edge of the window.
pub const RAIL_WIDTH: f32 = 64.;
/// The sidebar of the shell, right of the rail.
pub const SIDEBAR_WIDTH: f32 = 260.;
/// The space between the panels of the shell and around them.
pub const SHELL_GAP: f32 = 12.;
/// A Status column of the Board view.
pub const COLUMN_WIDTH: f32 = 272.;
/// The drawer of a Task, at the right of the Board view.
pub const DRAWER_WIDTH: f32 = 404.;

/// The width of the accent ring of a selected surface: the card whose Task is open, the chosen
/// option of a preference.
const SELECTED_RING_WIDTH: f32 = 2.;
/// How dark the shadow under a resting surface is.
const RESTING_SHADOW_OPACITY: f32 = 0.05;
/// How dark the shadow under a lifted surface is, such as a card being dragged.
const LIFTED_SHADOW_OPACITY: f32 = 0.18;
/// How dark the shadow under a tile lifted by the pointer is.
const HOVER_SHADOW_OPACITY: f32 = 0.3;
/// How dark the two shadows under the floating dock are, the wide one and the close one.
const DOCK_SHADOW_OPACITIES: (f32, f32) = (0.28, 0.18);
/// How dark the two shadows under the drawer are, the wide one and the close one.
const DRAWER_SHADOW_OPACITIES: (f32, f32) = (0.18, 0.06);

/// How dark the two shadows under a panel laid over the window are, the wide one and the close
/// one.
const OVERLAY_SHADOW_OPACITIES: (f32, f32) = (0.32, 0.1);
/// How dark the two shadows under a popover are, such as the date picker, the wide one and the
/// close one.
const POPOVER_SHADOW_OPACITIES: (f32, f32) = (0.2, 0.08);
/// How dark the two shadows under the sheet of a Task are, the wide one and the close one: it
/// floats over a scrim that already darkens the window.
const SHEET_SHADOW_OPACITIES: (f32, f32) = (0.22, 0.06);

/// The faint shadow a card or a form rests on.
pub fn resting_shadow() -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    vec![BoxShadow::new(px(0.), px(1.), tint.opacity(RESTING_SHADOW_OPACITY)).blur_radius(px(2.))]
}

/// The shadow a card rests on, with the accent ring of a selected surface eased in by `ring`
/// from 0 to 1. The ring draws over the resting shadow, which it hides once it is in.
pub fn selectable_shadow(ring: f32) -> Vec<BoxShadow> {
    let mut shadow = resting_shadow();
    if ring > 0. {
        let accent: Hsla = rgb(colors().accent).into();
        shadow.push(
            BoxShadow::new(px(0.), px(0.), accent.opacity(ring))
                .spread_radius(px(SELECTED_RING_WIDTH)),
        );
    }
    shadow
}

/// The shadow of a surface lifted above the board, such as a card being dragged, as far as it
/// is lifted: from none at 0 to full at 1.
pub fn lifted_shadow(lift: f32) -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    vec![
        BoxShadow::new(px(0.), px(18.), tint.opacity(LIFTED_SHADOW_OPACITY * lift))
            .blur_radius(px(40.)),
    ]
}

/// The shadow a tile rests on, deepening as the pointer lifts it: resting at 0, lifted at 1.
pub fn hover_shadow(lift: f32) -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    let mut shadow = resting_shadow();
    if lift > 0. {
        shadow.push(
            BoxShadow::new(px(0.), px(14.), tint.opacity(HOVER_SHADOW_OPACITY * lift))
                .blur_radius(px(28.))
                .spread_radius(px(-16.)),
        );
    }
    shadow
}

/// The deep shadow the dock floats on, above the board.
pub fn dock_shadow() -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    let (wide, close) = DOCK_SHADOW_OPACITIES;
    vec![
        BoxShadow::new(px(0.), px(18.), tint.opacity(wide)).blur_radius(px(40.)),
        BoxShadow::new(px(0.), px(2.), tint.opacity(close)).blur_radius(px(6.)),
    ]
}

/// The shadow the drawer of a Task floats on, above the board and the dock.
pub fn drawer_shadow() -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    let (wide, close) = DRAWER_SHADOW_OPACITIES;
    vec![
        BoxShadow::new(px(0.), px(28.), tint.opacity(wide)).blur_radius(px(64.)),
        BoxShadow::new(px(0.), px(2.), tint.opacity(close)).blur_radius(px(8.)),
    ]
}

/// The shadow the sheet of a Task floats on, over the dimmed window, as far as it has `lift`ed
/// from 0 to 1: the wide shadow spreads and drops as the sheet comes closer.
pub fn sheet_shadow(lift: f32) -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    let (wide, close) = SHEET_SHADOW_OPACITIES;
    let drop = 12. + 20. * lift;
    let blur = 32. + 48. * lift;
    vec![
        BoxShadow::new(px(0.), px(drop), tint.opacity(wide)).blur_radius(px(blur)),
        BoxShadow::new(px(0.), px(2.), tint.opacity(close)).blur_radius(px(8.)),
    ]
}

/// The shadow a popover floats on over the panel it opened from, such as the date picker, as far
/// as it has appeared from 0 to 1. It deepens by the cube of that: gpui fades each primitive on its
/// own, so a shadow at full strength would show through the panel while it is still faint.
pub fn popover_shadow(presence: f32) -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    let (wide, close) = POPOVER_SHADOW_OPACITIES;
    let strength = presence.clamp(0., 1.).powi(3);
    vec![
        BoxShadow::new(px(0.), px(16.), tint.opacity(wide * strength)).blur_radius(px(40.)),
        BoxShadow::new(px(0.), px(2.), tint.opacity(close * strength)).blur_radius(px(6.)),
    ]
}

/// The deep shadow a panel laid over the whole window floats on: the Command palette.
pub fn overlay_shadow() -> Vec<BoxShadow> {
    let tint: Hsla = rgb(colors().shadow).into();
    let (wide, close) = OVERLAY_SHADOW_OPACITIES;
    vec![
        BoxShadow::new(px(0.), px(32.), tint.opacity(wide)).blur_radius(px(80.)),
        BoxShadow::new(px(0.), px(2.), tint.opacity(close)).blur_radius(px(8.)),
    ]
}
