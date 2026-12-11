//! The colours of the Spatial design, named by the role they play. Values are `0xRRGGBB`, read
//! with `gpui_kit::rgb`.

use gpui_kit::{Hsla, Rgba, black, rgb, white};

/// The window behind every surface; also the rest fill of fields and chips.
pub const BACKGROUND: u32 = 0xF2F3F5;
/// Panels, cards and the sign-in form.
pub const SURFACE: u32 = 0xFFFFFF;
/// A well of text sunk into a surface, such as the description of a Task.
pub const WELL: u32 = 0xF7F8FA;
/// The footer of a floating panel, a step off its surface.
pub const FOOTER: u32 = 0xFAFAFB;
/// The edge of a surface, and dividers.
pub const BORDER: u32 = 0xE3E5EA;
/// The edge of a field under the pointer.
pub const BORDER_STRONG: u32 = 0xB9BEC7;
/// The track of a Subtask bar, a step lighter than a border.
pub const BORDER_SOFT: u32 = 0xEDEEF1;
/// The dashed edge of the mark of a Task assigned to nobody.
pub const UNASSIGNED: u32 = 0x9AA0A8;
/// The well a Status column sits in, a step darker than the window.
pub const COLUMN: u32 = 0xE9EBEE;
/// The fill a ghost button or a row takes under the pointer.
pub const HOVER: u32 = 0xECEEF1;
/// Text, and the fill of primary buttons.
pub const INK: u32 = 0x0E0F12;
/// A primary button under the pointer.
pub const INK_HOVER: u32 = 0x2A2D33;
/// The text of rows and of body copy, a step softer than ink.
pub const TEXT_STRONG: u32 = 0x2A2D33;
/// Icons of the rail and other secondary marks.
pub const TEXT_SECONDARY: u32 = 0x3D424C;
/// Secondary text: section titles, hints, labels.
pub const MUTED: u32 = 0x5B606B;
/// A Status that has no colour ClickUp could give, as the design's "To do".
pub const STATUS_FALLBACK: u32 = 0x868B94;
/// The views of the dock that are not the current one.
pub const DOCK_INACTIVE: u32 = 0xC9CDD4;
/// The one brand colour: focus, selection and calls to action.
pub const ACCENT: u32 = 0xFF5A1F;
/// The accent fill of a call to action under the pointer.
pub const ACCENT_HOVER: u32 = 0xFF7240;
/// The edge of a field whose value was refused.
pub const INVALID: u32 = 0xC2410C;
/// The mark of something that went through, and the soft disc behind it.
pub const SUCCESS: u32 = 0x1F7A47;
pub const SUCCESS_SOFT: u32 = 0xDDF3E4;
/// The soft fills of the people of the sample board on the sign-in screen.
pub const TINT_BLUE: u32 = 0xD9E4FF;
pub const TINT_GREEN: u32 = SUCCESS_SOFT;
pub const TINT_ORANGE: u32 = AVATAR_FALLBACK;
/// A Status that is done, as the design's "Done".
pub const STATUS_DONE: u32 = 0x3FA66B;
/// The columns of a board laid on ink, on the sign-in screen, and the text on it.
pub const INK_COLUMN: u32 = 0x1B1D22;
pub const ON_INK_STRONG: u32 = 0xD5D8DE;
pub const ON_INK_MUTED: u32 = 0xA9AEB8;
/// A link under the pointer.
pub const LINK_HOVER: u32 = 0xB93A0A;
/// Text that reports a failure.
pub const DANGER: u32 = 0xA61B12;
/// The marks of the priorities of a Task, from the most to the least urgent.
pub const PRIORITY_URGENT: u32 = 0xE5383B;
pub const PRIORITY_HIGH: u32 = 0xF59F00;
pub const PRIORITY_NORMAL: u32 = 0x4C6EF5;
pub const PRIORITY_LOW: u32 = 0x868B94;
/// A due date that has passed, and its text.
pub const OVERDUE: u32 = 0xFDE8E7;
pub const OVERDUE_TEXT: u32 = 0xA61B12;
/// A due date that is today or tomorrow, and its text.
pub const DUE_SOON: u32 = 0xFFEDE5;
pub const DUE_SOON_TEXT: u32 = 0xA8370B;
/// The groups of Statuses the tiles of the Folder page count Tasks in, and the mark of a Task
/// past its due date among them.
pub const GROUP_TO_DO: u32 = 0xC9CDD3;
pub const GROUP_IN_PROGRESS: u32 = 0x3B5BDB;
pub const GROUP_DONE: u32 = 0x2F9E44;
pub const GROUP_OVERDUE: u32 = 0xE5383B;
/// A calm blue tint and its text, for what is planned and not started.
pub const INFO_TINT: u32 = 0xDCE6FF;
pub const INFO_TEXT: u32 = 0x1D3A86;
/// A green tint and its text, for what is done.
pub const SUCCESS_TINT: u32 = 0xD9F2E1;
pub const SUCCESS_TEXT: u32 = 0x1A5A31;
/// The fill and the edge of the card of a Task past its due date.
pub const OVERDUE_CARD: u32 = 0xFFF6F5;
pub const OVERDUE_CARD_BORDER: u32 = 0xF5C2BF;
/// A person's avatar when ClickUp gives it no colour, and its initials.
pub const AVATAR_FALLBACK: u32 = 0xFFE1D3;
pub const AVATAR_FALLBACK_TEXT: u32 = 0x7A2A0C;

/// Above this relative luminance, black text reads better than white on a colour.
const LIGHT_COLOR_LUMINANCE: f32 = 0.6;

/// A colour as ClickUp gives it, a hex code such as `#7b68ee`; none when it gives none, or one
/// that does not read.
pub fn clickup_color(color: Option<&str>) -> Option<Rgba> {
    color.and_then(|color| Rgba::try_from(color).ok())
}

/// The colour ClickUp gives a Status, such as `#3b5bdb`, or a neutral grey when it gives none
/// that reads.
pub fn status_color(color: Option<&str>) -> Hsla {
    clickup_color(color)
        .unwrap_or_else(|| rgb(STATUS_FALLBACK))
        .into()
}

/// The text colour that stands out on `background`, a colour ClickUp gives such as a Space's.
pub fn readable_on(background: Rgba) -> Hsla {
    let luminance = 0.299 * background.r + 0.587 * background.g + 0.114 * background.b;
    if luminance > LIGHT_COLOR_LUMINANCE {
        black()
    } else {
        white()
    }
}
