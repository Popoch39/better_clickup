//! The sample board the sign-in screen shows: three Status columns of a sprint and a few cards.

use crate::theme::palette::{
    ACCENT, STATUS_DONE, STATUS_FALLBACK, TINT_BLUE, TINT_GREEN, TINT_ORANGE,
};

pub(super) struct SampleColumn {
    pub(super) name: &'static str,
    pub(super) count: &'static str,
    pub(super) dot: u32,
    pub(super) cards: &'static [SampleCard],
}

pub(super) struct SampleCard {
    pub(super) name: &'static str,
    pub(super) due: &'static str,
    /// The fill of the avatar of whom the card is assigned to.
    pub(super) avatar: u32,
}

const fn card(name: &'static str, due: &'static str, avatar: u32) -> SampleCard {
    SampleCard { name, due, avatar }
}

pub(super) const SAMPLE_BOARD: [SampleColumn; 3] = [
    SampleColumn {
        name: "To do",
        count: "6",
        dot: STATUS_FALLBACK,
        cards: &[
            card("Draft release notes", "Dec 14", TINT_BLUE),
            card("Audit keyboard shortcuts", "Dec 16", TINT_ORANGE),
        ],
    },
    SampleColumn {
        name: "In progress",
        count: "3",
        dot: ACCENT,
        cards: &[
            card("Board drag and drop", "Today", TINT_ORANGE),
            card("Command palette ranking", "Dec 12", TINT_GREEN),
            card("Cover images", "Dec 13", TINT_BLUE),
        ],
    },
    SampleColumn {
        name: "Done",
        count: "11",
        dot: STATUS_DONE,
        cards: &[card("Sign in through the Gateway", "Dec 9", TINT_GREEN)],
    },
];
