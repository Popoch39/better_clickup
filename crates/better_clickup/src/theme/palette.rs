//! The colours of the Spatial design, named by the role they play, and the palette of the Theme
//! the interface draws in now. Values are `0xRRGGBB`, read with `gpui_kit::rgb`.

use gpui_kit::{Hsla, Rgba, black, rgb, white};

use super::Theme;

/// Every colour of a Theme, named by the role it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The window behind every surface; also the rest fill of fields and chips.
    pub background: u32,
    /// Panels, cards and the sign-in form.
    pub surface: u32,
    /// A well of text sunk into a surface, such as the description of a Task.
    pub well: u32,
    /// The footer of a floating panel, a step off its surface.
    pub footer: u32,
    /// The edge of a surface, and dividers.
    pub border: u32,
    /// The edge of a field under the pointer.
    pub border_strong: u32,
    /// The track of a Subtask bar, a step softer than a border.
    pub border_soft: u32,
    /// The dashed edge of the mark of a Task assigned to nobody.
    pub unassigned: u32,
    /// The well a Status column sits in, a step off the window.
    pub column: u32,
    /// The fill a ghost button or a row takes under the pointer.
    pub hover: u32,
    /// Text, and the fill of primary buttons.
    pub ink: u32,
    /// A primary button under the pointer.
    pub ink_hover: u32,
    /// Text and marks laid on an ink fill, such as the label of a primary button.
    pub on_ink: u32,
    /// The fill that marks the current place, such as the page of the rail or the List open in
    /// the sidebar; under the pointer; and the text on it. Ink in the light Theme, a raised
    /// surface in the dark ones.
    pub current: u32,
    pub current_hover: u32,
    pub on_current: u32,
    /// The text of rows and of body copy, a step softer than ink.
    pub text_strong: u32,
    /// Icons of the rail and other secondary marks.
    pub text_secondary: u32,
    /// Secondary text: section titles, hints, labels.
    pub muted: u32,
    /// A Status that has no colour ClickUp could give, as the design's "To do".
    pub status_fallback: u32,
    /// The views of the dock that cannot be chosen.
    pub dock_inactive: u32,
    /// The track of a switch while it is off.
    pub switch_off: u32,
    /// The pill that slides under the current view of the dock, and the text on it.
    pub dock_pill: u32,
    pub on_dock_pill: u32,
    /// The one brand colour: focus, selection and calls to action.
    pub accent: u32,
    /// The accent fill of a call to action under the pointer.
    pub accent_hover: u32,
    /// Text laid on the accent, such as the label of a call to action.
    pub on_accent: u32,
    /// The edge of a field whose value was refused.
    pub invalid: u32,
    /// The mark of something that went through, and the soft disc behind it.
    pub success: u32,
    pub success_soft: u32,
    /// The soft fills of the people of the sample board on the sign-in screen.
    pub tint_blue: u32,
    pub tint_green: u32,
    pub tint_orange: u32,
    /// A Status that is done, as the design's "Done".
    pub status_done: u32,
    /// A panel laid in ink: the dock, and the board shown on the sign-in screen; its title.
    pub ink_panel: u32,
    pub on_ink_panel: u32,
    /// The columns of the board shown on the sign-in screen, and the text on them.
    pub ink_column: u32,
    pub on_ink_strong: u32,
    pub on_ink_muted: u32,
    /// A link under the pointer.
    pub link_hover: u32,
    /// Text that reports a failure.
    pub danger: u32,
    /// The marks of the priorities of a Task, from the most to the least urgent.
    pub priority_urgent: u32,
    pub priority_high: u32,
    pub priority_normal: u32,
    pub priority_low: u32,
    /// A due date that has passed, and its text.
    pub overdue: u32,
    pub overdue_text: u32,
    /// A due date that is today or tomorrow, and its text.
    pub due_soon: u32,
    pub due_soon_text: u32,
    /// The groups of Statuses the tiles of the Folder page count Tasks in, and the mark of a Task
    /// past its due date among them.
    pub group_to_do: u32,
    pub group_in_progress: u32,
    pub group_done: u32,
    pub group_overdue: u32,
    /// A calm blue tint and its text, for what is planned and not started.
    pub info_tint: u32,
    pub info_text: u32,
    /// A green tint and its text, for what is done.
    pub success_tint: u32,
    pub success_text: u32,
    /// The fill and the edge of the card of a Task past its due date.
    pub overdue_card: u32,
    pub overdue_card_border: u32,
    /// A person's avatar when ClickUp gives it no colour, and its initials.
    pub avatar_fallback: u32,
    pub avatar_fallback_text: u32,
    /// What shadows, scrims and the chips laid over images are tinted with: dark in every theme.
    pub shadow: u32,
}

/// The palette of the Theme the interface draws in now. Read while rendering, from anywhere: a
/// change of Theme draws every window again.
pub fn colors() -> &'static Palette {
    Theme::current().palette()
}

/// How strongly a colour ClickUp gives tints the pill it marks, such as a tag.
const TINT_OPACITY: f32 = 0.18;
/// The text of a tint keeps at least this lightness on a dark Theme, and at most this one on the
/// light Theme, so that it reads on the surface whatever the colour.
const DARK_TINT_TEXT_LIGHTNESS: f32 = 0.78;
const LIGHT_TINT_TEXT_LIGHTNESS: f32 = 0.36;

/// How strongly the colour of a Status tints the well of its column: enough to tell the columns
/// apart at a glance, little enough to stay calm under their cards.
const COLUMN_TINT_OPACITY: f32 = 0.12;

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
        .unwrap_or_else(|| rgb(colors().status_fallback))
        .into()
}

/// The well of the column of a Status of colour `color`, in the current Theme: the column well
/// seen through a pale veil of the colour, as ClickUp tints its Board columns.
pub fn column_tint(color: Hsla) -> Hsla {
    tinted_well(rgb(colors().column).into(), color)
}

/// `well` with `color` laid over it at [`COLUMN_TINT_OPACITY`]: opaque, so that the cards and
/// the window behind do not show through.
fn tinted_well(well: Hsla, color: Hsla) -> Hsla {
    well.blend(color.opacity(COLUMN_TINT_OPACITY))
}

/// A colour ClickUp gives, as a soft fill and the text in its hue that reads on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    pub fill: Hsla,
    pub text: Hsla,
}

/// The tint of a colour ClickUp gives, such as a tag's, in the current Theme; none when it gives
/// none that reads.
pub fn clickup_tint(color: Option<&str>) -> Option<Tint> {
    let color: Hsla = clickup_color(color)?.into();
    Some(tint(color, Theme::current().is_dark()))
}

/// `color` as a soft fill, and its text lightened on a `dark` Theme or darkened on the light one.
fn tint(color: Hsla, dark: bool) -> Tint {
    let lightness = if dark {
        color.l.max(DARK_TINT_TEXT_LIGHTNESS)
    } else {
        color.l.min(LIGHT_TINT_TEXT_LIGHTNESS)
    };
    Tint {
        fill: color.opacity(TINT_OPACITY),
        text: Hsla {
            l: lightness,
            a: 1.,
            ..color
        },
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A dark red, as ClickUp gives tags.
    fn maroon() -> Hsla {
        clickup_color(Some("#800000"))
            .expect("a hex code reads")
            .into()
    }

    #[test]
    fn a_dark_colour_lightens_to_read_on_a_dark_theme() {
        assert_eq!(tint(maroon(), true).text.l, DARK_TINT_TEXT_LIGHTNESS);
    }

    #[test]
    fn a_light_colour_darkens_to_read_on_the_light_theme() {
        let pale: Hsla = clickup_color(Some("#ffd8a8"))
            .expect("a hex code reads")
            .into();
        assert_eq!(tint(pale, false).text.l, LIGHT_TINT_TEXT_LIGHTNESS);
    }

    #[test]
    fn a_tint_keeps_the_hue_of_its_colour() {
        assert_eq!(tint(maroon(), true).text.h, maroon().h);
    }

    /// The dark grey well of a column, as the dark Themes have it.
    fn dark_well() -> Hsla {
        rgb(0x14161B).into()
    }

    #[test]
    fn a_column_tint_leans_towards_the_colour_of_its_status() {
        let tinted = Rgba::from(tinted_well(dark_well(), maroon()));
        assert!(tinted.r > tinted.g, "{tinted:?}");
    }

    #[test]
    fn a_column_tint_stays_close_to_the_well() {
        let (well, tinted) = (dark_well(), tinted_well(dark_well(), maroon()));
        assert!((tinted.l - well.l).abs() < 0.05, "{tinted:?}");
    }

    #[test]
    fn a_column_tint_is_opaque() {
        assert_eq!(tinted_well(dark_well(), maroon()).a, 1.);
    }

    #[test]
    fn the_fill_of_a_tint_is_its_colour_seen_through() {
        assert_eq!(tint(maroon(), true).fill.a, TINT_OPACITY);
    }
}
