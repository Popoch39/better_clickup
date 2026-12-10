//! The colours of the Spatial design, named by the role they play. Values are `0xRRGGBB`, read
//! with `gpui_kit::rgb`.

/// The window behind every surface; also the rest fill of fields and chips.
pub const BACKGROUND: u32 = 0xF2F3F5;
/// Panels, cards and the sign-in form.
pub const SURFACE: u32 = 0xFFFFFF;
/// The edge of a surface, and dividers.
pub const BORDER: u32 = 0xE3E5EA;
/// The edge of a field under the pointer.
pub const BORDER_STRONG: u32 = 0xB9BEC7;
/// The fill a ghost button or a row takes under the pointer.
pub const HOVER: u32 = 0xECEEF1;
/// Text, and the fill of primary buttons.
pub const INK: u32 = 0x0E0F12;
/// A primary button under the pointer.
pub const INK_HOVER: u32 = 0x2A2D33;
/// Secondary text: section titles, hints, labels.
pub const MUTED: u32 = 0x5B606B;
/// The one brand colour: focus, selection and calls to action.
pub const ACCENT: u32 = 0xFF5A1F;
/// A link under the pointer.
pub const LINK_HOVER: u32 = 0xB93A0A;
/// Text that reports a failure.
pub const DANGER: u32 = 0xA61B12;
