//! The Themes the interface can draw in, and the one it draws in now.

use std::sync::atomic::{AtomicU8, Ordering};

use super::fonts::{self, Typefaces};
use super::palette::Palette;
use super::palettes::{CARBON, EMBER, LIGHT, MIDNIGHT, OBSIDIAN, SPECTRAL};

/// The Theme the interface draws in now, as its place in [`Theme::ALL`]. A process-wide value
/// rather than a gpui global, so that every element reads its colours without a context, as it
/// read the constants this replaces. Written on the UI thread only.
static CURRENT: AtomicU8 = AtomicU8::new(Theme::Light as u8);

/// A set of colours the whole interface draws in, chosen in the Preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Spatial: light surfaces on a cool grey window.
    #[default]
    Light,
    /// Cold graphite, surfaces that rise lighter the closer they float.
    Carbon,
    /// Near black, smoked glass panels.
    Obsidian,
    /// Night blue, a coral accent.
    Midnight,
    /// Warm charcoal, an amber accent.
    Ember,
    /// Spectral: violet dusk ground, flat inks, a cream accent.
    Spectral,
}

impl Theme {
    /// Every Theme, in the order the Preferences offer them.
    pub const ALL: [Self; 6] = [
        Self::Light,
        Self::Carbon,
        Self::Obsidian,
        Self::Midnight,
        Self::Ember,
        Self::Spectral,
    ];

    /// The Theme the interface draws in now.
    pub fn current() -> Self {
        let index = usize::from(CURRENT.load(Ordering::Relaxed));
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// Makes this Theme the one the interface draws in. Windows draw in it once refreshed.
    pub(super) fn make_current(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }

    /// The colours of this Theme.
    pub fn palette(self) -> &'static Palette {
        match self {
            Self::Light => &LIGHT,
            Self::Carbon => &CARBON,
            Self::Obsidian => &OBSIDIAN,
            Self::Midnight => &MIDNIGHT,
            Self::Ember => &EMBER,
            Self::Spectral => &SPECTRAL,
        }
    }

    /// The families this Theme sets its text, titles and data in.
    pub fn typefaces(self) -> Typefaces {
        match self {
            Self::Light | Self::Carbon | Self::Obsidian | Self::Midnight | Self::Ember => {
                fonts::SPATIAL
            }
            Self::Spectral => fonts::SPECTRAL,
        }
    }

    /// Whether this Theme draws light text on dark surfaces.
    pub fn is_dark(self) -> bool {
        self != Self::Light
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_sits_at_its_own_place_in_all() {
        for (index, theme) in Theme::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(theme as u8), index);
        }
    }

    #[test]
    fn only_the_light_theme_is_light() {
        let dark: Vec<Theme> = Theme::ALL
            .into_iter()
            .filter(|theme| theme.is_dark())
            .collect();

        assert_eq!(
            dark,
            [
                Theme::Carbon,
                Theme::Obsidian,
                Theme::Midnight,
                Theme::Ember,
                Theme::Spectral
            ]
        );
    }

    #[test]
    fn only_the_spectral_theme_sets_its_text_in_geist() {
        let geist: Vec<Theme> = Theme::ALL
            .into_iter()
            .filter(|theme| theme.typefaces() == fonts::SPECTRAL)
            .collect();

        assert_eq!(geist, [Theme::Spectral]);
    }
}
