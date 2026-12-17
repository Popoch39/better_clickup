//! The sample board the sign-in screen shows: three Status columns of a sprint and a few cards.

use crate::theme::palette::Palette;

pub(super) struct SampleColumn {
    pub(super) name: &'static str,
    pub(super) count: &'static str,
    /// The colour of its Status, as the palette of the current Theme names it.
    pub(super) dot: fn(&Palette) -> u32,
    pub(super) cards: &'static [SampleCard],
}

pub(super) struct SampleCard {
    pub(super) name: &'static str,
    pub(super) due: &'static str,
    /// The fill of the avatar of whom the card is assigned to, as the palette of the current Theme
    /// names it.
    pub(super) avatar: fn(&Palette) -> u32,
}

const fn card(name: &'static str, due: &'static str, avatar: fn(&Palette) -> u32) -> SampleCard {
    SampleCard { name, due, avatar }
}

pub(super) const SAMPLE_BOARD: [SampleColumn; 3] = [
    SampleColumn {
        name: "To do",
        count: "6",
        dot: |palette| palette.status_fallback,
        cards: &[
            card("Draft release notes", "Dec 14", |palette| palette.tint_blue),
            card("Audit keyboard shortcuts", "Dec 16", |palette| {
                palette.tint_orange
            }),
        ],
    },
    SampleColumn {
        name: "In progress",
        count: "3",
        dot: |palette| palette.accent,
        cards: &[
            card("Board drag and drop", "Today", |palette| {
                palette.tint_orange
            }),
            card("Command palette ranking", "Dec 12", |palette| {
                palette.tint_green
            }),
            card("Cover images", "Dec 13", |palette| palette.tint_blue),
        ],
    },
    SampleColumn {
        name: "Done",
        count: "11",
        dot: |palette| palette.status_done,
        cards: &[card("Sign in through ClickUp", "Dec 9", |palette| {
            palette.tint_green
        })],
    },
];
