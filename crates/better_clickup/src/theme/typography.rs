//! The type of the interface: the families of the current Theme, one for text, the default of
//! every window, one for titles and one for data.

use gpui_kit::Styled;

use gpui_kit::px;

use super::Theme;

/// Body text, in pixels. The theme makes it the root size, so `rems(1.)` is this size too.
pub const TEXT_SIZE: f32 = 13.;
/// Notes, separators and secondary lines.
pub const SMALL_TEXT_SIZE: f32 = 12.;

/// Sets an element in one of the faces of the current Theme.
pub trait Typography: Styled + Sized {
    /// The title face, for titles, headings and the large figures of stats.
    fn title_font(self) -> Self {
        self.font_family(Theme::current().typefaces().title)
    }

    /// The data face, for ids, dates, counts and other figures set among text.
    fn data_font(self) -> Self {
        self.font_family(Theme::current().typefaces().data)
    }

    /// The text face at the body size, which the root of the window sets for everything in it.
    /// What gpui draws outside that root, such as the card under the pointer during a drag, sets
    /// it itself.
    fn text_font(self) -> Self {
        self.font_family(Theme::current().typefaces().text)
            .text_size(px(TEXT_SIZE))
    }
}

impl<E: Styled> Typography for E {}
