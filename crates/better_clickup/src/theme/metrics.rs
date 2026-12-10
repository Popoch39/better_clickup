//! The shapes of the Spatial design: corner radii and the shadow surfaces rest on.

use gpui_kit::{BoxShadow, Hsla, px, rgb};

use super::palette::INK;

/// Panels: the sidebar, the List header, Status columns, the sign-in form.
pub const RADIUS_PANEL: f32 = 14.;
/// Cards and full-width buttons.
pub const RADIUS_CARD: f32 = 12.;
/// Fields and toolbar buttons.
pub const RADIUS_CONTROL: f32 = 10.;
/// Rows of the sidebar tree.
pub const RADIUS_ROW: f32 = 9.;

/// The rail of the shell, down the left edge of the window.
pub const RAIL_WIDTH: f32 = 64.;
/// The sidebar of the shell, right of the rail.
pub const SIDEBAR_WIDTH: f32 = 260.;
/// The space between the panels of the shell and around them.
pub const SHELL_GAP: f32 = 12.;

/// How dark the shadow under a resting surface is.
const RESTING_SHADOW_OPACITY: f32 = 0.05;

/// The faint shadow a card or a form rests on.
pub fn resting_shadow() -> Vec<BoxShadow> {
    let ink: Hsla = rgb(INK).into();
    vec![BoxShadow::new(px(0.), px(1.), ink.opacity(RESTING_SHADOW_OPACITY)).blur_radius(px(2.))]
}
