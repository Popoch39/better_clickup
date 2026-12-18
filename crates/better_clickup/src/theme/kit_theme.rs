//! The gpui-kit theme of the application: its components drawn in the palette and the type of the
//! current Theme, in the Spatial radii, and kept in step with the Theme the Preferences hold.

use gpui_kit::component::{Theme as KitTheme, ThemeColor, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb};

use super::Theme;
use super::fonts;
use super::metrics::{RADIUS_CONTROL, RADIUS_PANEL};
use super::motion::{CONTROL, EASE, QUICK, SLOW};
use super::palette::Palette;
use super::typography::TEXT_SIZE;
use crate::preferences::Preferences;

/// How strongly selected text is tinted with the accent.
const SELECTION_OPACITY: f32 = 0.2;
/// How strongly a drop target is tinted with the accent.
const DROP_TARGET_OPACITY: f32 = 0.08;

/// Registers the embedded fonts and dresses gpui-kit in the Spatial design, drawn in `theme`.
/// Call it right after `gpui_kit::init`, which installs the default theme this one edits. The
/// theme is applied even when the fonts fail to register: text then falls back to the system's.
pub fn install(theme: Theme, cx: &mut App) -> anyhow::Result<()> {
    let registered = fonts::register(cx);
    apply(theme, cx);
    registered
}

/// Draws the interface in the Theme the Preferences hold from now on, whenever it changes.
pub fn follow_preferences(cx: &mut App) {
    let preferences = Preferences::global(cx);
    cx.observe(&preferences, |preferences, cx| {
        let theme = preferences.read(cx).theme();
        // The Preferences change for other choices too: those draw nothing again here.
        if theme != Theme::current() {
            apply(theme, cx);
        }
    })
    .detach();
}

/// Makes `theme` the one the interface draws in, and every window draws again in it. gpui-kit
/// first loads its own theme of the same lightness, so that a slot this palette does not set
/// still suits it, then takes the Spatial palette, type, radii and motion over it.
fn apply(theme: Theme, cx: &mut App) {
    theme.make_current();
    let mode = if theme.is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    KitTheme::change(mode, None, cx);
    KitTheme::update(cx, |kit_theme| dress(kit_theme, theme));
}

/// Dresses the gpui-kit theme in the palette and the text face of `theme`, and in the Spatial
/// radii and motion.
fn dress(kit_theme: &mut KitTheme, theme: Theme) {
    apply_palette(&mut kit_theme.colors, theme.palette());
    kit_theme.font_family = theme.typefaces().text.into();
    kit_theme.font_size = px(TEXT_SIZE);
    kit_theme.radius = px(RADIUS_CONTROL);
    kit_theme.radius_lg = px(RADIUS_PANEL);
    let motion_tokens = &mut kit_theme.motion;
    motion_tokens.duration_fast = QUICK;
    motion_tokens.duration_normal = CONTROL;
    motion_tokens.duration_slow = SLOW;
    motion_tokens.easing_enter = EASE;
    motion_tokens.easing_exit = EASE;
    motion_tokens.easing_move = EASE;
}

/// Points the colour slots gpui-kit components read at the Spatial palette. gpui-kit's
/// "accent" is the fill of a hovered or highlighted item, not a brand colour: the Spatial
/// accent goes to the focus ring, the selection and drag and drop instead.
fn apply_palette(colors: &mut ThemeColor, palette: &Palette) {
    let color = |hex: u32| -> Hsla { rgb(hex).into() };
    let (background, surface, border, hover) = (
        color(palette.background),
        color(palette.surface),
        color(palette.border),
        color(palette.hover),
    );
    let (ink, ink_hover, muted, accent) = (
        color(palette.ink),
        color(palette.ink_hover),
        color(palette.muted),
        color(palette.accent),
    );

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
    let on_ink = color(palette.on_ink);
    colors.primary_foreground = on_ink;
    colors.button_primary = ink;
    colors.button_primary_hover = ink_hover;
    colors.button_primary_active = ink_hover;
    colors.button_primary_foreground = on_ink;

    colors.secondary = surface;
    colors.secondary_hover = hover;
    colors.secondary_active = hover;
    colors.secondary_foreground = ink;
    colors.button = surface;
    colors.button_hover = hover;
    colors.button_active = hover;
    colors.button_foreground = ink;

    colors.link = ink;
    colors.link_hover = color(palette.link_hover);
    colors.link_active = color(palette.link_hover);
    colors.danger = color(palette.danger);

    // The switch of a setting: an empty track of the strong border, a knob in the ink that
    // sits on the accent, which fills the track once on.
    colors.switch = color(palette.border_strong);
    colors.switch_thumb = color(palette.on_accent);

    colors.drag_border = accent;
    colors.drop_target = accent.opacity(DROP_TARGET_OPACITY);
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::ThemeColor;
    use gpui_kit::{Hsla, rgb};

    use super::apply_palette;
    use crate::theme::Theme;

    fn hex(value: u32) -> Hsla {
        rgb(value).into()
    }

    #[test]
    fn gpui_kit_components_take_the_spatial_palette() {
        let mut colors = ThemeColor::default();

        apply_palette(&mut colors, Theme::Light.palette());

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
