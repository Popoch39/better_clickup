//! The gpui-kit theme of the application: its components drawn in the Spatial palette, type and
//! radii.

use gpui_kit::component::{Theme, ThemeColor};
use gpui_kit::{App, Hsla, px, rgb};

use super::fonts::{self, TEXT_FAMILY};
use super::metrics::{RADIUS_CONTROL, RADIUS_PANEL};
use super::motion::{CONTROL, EASE, QUICK, SLOW};
use super::palette::{
    ACCENT, BACKGROUND, BORDER, DANGER, HOVER, INK, INK_HOVER, LINK_HOVER, MUTED, SURFACE,
};
use super::typography::TEXT_SIZE;

/// How strongly selected text is tinted with the accent.
const SELECTION_OPACITY: f32 = 0.2;
/// How strongly a drop target is tinted with the accent.
const DROP_TARGET_OPACITY: f32 = 0.08;

/// Registers the embedded fonts and dresses gpui-kit in the Spatial design. Call it right after
/// `gpui_kit::init`, which installs the default theme this one edits. The theme is applied even
/// when the fonts fail to register: text then falls back to the system's.
pub fn install(cx: &mut App) -> anyhow::Result<()> {
    let registered = fonts::register(cx);
    Theme::update(cx, |theme| {
        apply_palette(&mut theme.colors);
        theme.font_family = TEXT_FAMILY.into();
        theme.font_size = px(TEXT_SIZE);
        theme.radius = px(RADIUS_CONTROL);
        theme.radius_lg = px(RADIUS_PANEL);
        let motion_tokens = &mut theme.motion;
        motion_tokens.duration_fast = QUICK;
        motion_tokens.duration_normal = CONTROL;
        motion_tokens.duration_slow = SLOW;
        motion_tokens.easing_enter = EASE;
        motion_tokens.easing_exit = EASE;
        motion_tokens.easing_move = EASE;
    });
    registered
}

/// Points the colour slots gpui-kit components read at the Spatial palette. gpui-kit's
/// "accent" is the fill of a hovered or highlighted item, not a brand colour: the Spatial
/// accent goes to the focus ring, the selection and drag and drop instead.
fn apply_palette(colors: &mut ThemeColor) {
    let color = |hex: u32| -> Hsla { rgb(hex).into() };
    let (background, surface, border, hover) = (
        color(BACKGROUND),
        color(SURFACE),
        color(BORDER),
        color(HOVER),
    );
    let (ink, ink_hover, muted, accent) =
        (color(INK), color(INK_HOVER), color(MUTED), color(ACCENT));

    colors.background = background;
    colors.foreground = ink;
    colors.border = border;
    colors.input = border;
    colors.caret = ink;
    colors.ring = accent;
    colors.selection = accent.opacity(SELECTION_OPACITY);
    colors.muted = background;
    colors.muted_foreground = muted;
    colors.skeleton = border;
    colors.progress_bar = ink;

    colors.popover = surface;
    colors.popover_foreground = ink;
    colors.sidebar = surface;
    colors.sidebar_foreground = ink;
    colors.sidebar_border = border;
    colors.window_border = border;

    colors.accent = hover;
    colors.accent_foreground = ink;
    colors.list_hover = hover;

    colors.primary = ink;
    colors.primary_hover = ink_hover;
    colors.primary_active = ink_hover;
    colors.primary_foreground = surface;
    colors.button_primary = ink;
    colors.button_primary_hover = ink_hover;
    colors.button_primary_active = ink_hover;
    colors.button_primary_foreground = surface;

    colors.secondary = surface;
    colors.secondary_hover = hover;
    colors.secondary_active = hover;
    colors.secondary_foreground = ink;
    colors.button = surface;
    colors.button_hover = hover;
    colors.button_active = hover;
    colors.button_foreground = ink;

    colors.link = ink;
    colors.link_hover = color(LINK_HOVER);
    colors.link_active = color(LINK_HOVER);
    colors.danger = color(DANGER);

    colors.drag_border = accent;
    colors.drop_target = accent.opacity(DROP_TARGET_OPACITY);
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::ThemeColor;
    use gpui_kit::{Hsla, rgb};

    use super::apply_palette;

    fn hex(value: u32) -> Hsla {
        rgb(value).into()
    }

    #[test]
    fn gpui_kit_components_take_the_spatial_palette() {
        let mut colors = ThemeColor::default();

        apply_palette(&mut colors);

        assert_eq!(colors.background, hex(0xF2F3F5));
        assert_eq!(colors.popover, hex(0xFFFFFF));
        assert_eq!(colors.border, hex(0xE3E5EA));
        assert_eq!(colors.input, hex(0xE3E5EA));
        assert_eq!(colors.foreground, hex(0x0E0F12));
        assert_eq!(colors.primary, hex(0x0E0F12));
        assert_eq!(colors.button_primary, hex(0x0E0F12));
        assert_eq!(colors.muted_foreground, hex(0x5B606B));
        assert_eq!(colors.ring, hex(0xFF5A1F));
    }
}
