//! The type of the Spatial design: Inter for text, the default of every window, and Space Grotesk
//! for titles, ids and numbers.

use gpui_kit::Styled;

use super::fonts::DISPLAY_FAMILY;

/// Body text, in pixels. The theme makes it the root size, so `rems(1.)` is this size too.
pub const TEXT_SIZE: f32 = 13.;
/// Notes, separators and secondary lines.
pub const SMALL_TEXT_SIZE: f32 = 12.;

/// Sets an element in the display face of the design.
pub trait Typography: Styled + Sized {
    /// Space Grotesk, for titles, ids and numbers.
    fn display_font(self) -> Self {
        self.font_family(DISPLAY_FAMILY)
    }
}

impl<E: Styled> Typography for E {}
