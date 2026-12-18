//! Which groups of the List view are open, and how far each one that the user just opened or
//! closed has folded. A group folds over a fixed time on the design's curve, or at once when the
//! system asks for reduced motion; the view moves it on, frame after frame, while one does. Only
//! the rows of a group on screen fold: those off screen come or go at once, so that a frame of a
//! long group folding draws no more rows than the screen holds.

use std::collections::HashMap;
use std::ops::Range;
use std::time::{Duration, Instant};

use clickup::Status;

use crate::theme::motion::EASE;

/// How long a group takes to open or close, as the design's `grid-template-rows` transition.
const FOLD: Duration = Duration::from_millis(240);

/// How far a group is folded, from 0 (open) to 1 (closed).
pub type Folded = f32;

/// Every row of a group, by its place in the group.
pub const ALL_ROWS: Range<usize> = 0..usize::MAX;

/// A group opening or closing.
#[derive(Clone, Debug)]
struct Motion {
    from: Folded,
    to: Folded,
    start: Instant,
    /// The rows of the group that fold, by their place in it.
    rows: Range<usize>,
}

impl Motion {
    /// How far the group is folded at `now`, and whether it has got there.
    fn at(&self, now: Instant) -> (Folded, bool) {
        let progress = now.saturating_duration_since(self.start).as_secs_f32() / FOLD.as_secs_f32();
        let eased = EASE.sample(progress.min(1.));
        (self.from + (self.to - self.from) * eased, progress >= 1.)
    }
}

/// The groups the user opened or closed, by the name of their Status, over the default: a group
/// is open unless its Status is done.
#[derive(Default)]
pub struct GroupFolds {
    open: HashMap<String, bool>,
    motions: HashMap<String, Motion>,
}

impl GroupFolds {
    /// Whether the group of `status` is open, or opening.
    pub fn is_open(&self, status: &Status) -> bool {
        self.open
            .get(&status.name)
            .copied()
            .unwrap_or(!status.is_done())
    }

    /// The rows of the group of `status` it shows, by their place in it: all of them while it is
    /// open, none once closed, and those that fold while it opens or closes.
    pub fn shown_rows(&self, status: &Status) -> Range<usize> {
        match self.motions.get(&status.name) {
            Some(motion) => motion.rows.clone(),
            None if self.is_open(status) => ALL_ROWS,
            None => 0..0,
        }
    }

    /// Whether a group is opening or closing.
    pub fn is_moving(&self) -> bool {
        !self.motions.is_empty()
    }

    /// The names of the Statuses whose group is opening or closing.
    pub fn moving(&self) -> impl Iterator<Item = &str> {
        self.motions.keys().map(String::as_str)
    }

    /// How far the group of `status` is folded at `now`.
    pub fn folded(&self, status: &Status, now: Instant) -> Folded {
        match self.motions.get(&status.name) {
            Some(motion) => motion.at(now).0,
            None if self.is_open(status) => 0.,
            None => 1.,
        }
    }

    /// Opens the group of `status` if it is closed, closes it otherwise, from where it stands at
    /// `now`: over [`FOLD`] when it `animates`, folding its `rows` alone, at once otherwise.
    pub fn toggle(&mut self, status: &Status, now: Instant, animates: bool, rows: Range<usize>) {
        let from = self.folded(status, now);
        let open = !self.is_open(status);
        self.open.insert(status.name.clone(), open);
        if !animates {
            self.motions.remove(&status.name);
            return;
        }
        let to = if open { 0. } else { 1. };
        self.motions.insert(
            status.name.clone(),
            Motion {
                from,
                to,
                start: now,
                rows,
            },
        );
    }

    /// Forgets the motions that ended by `now`; true when one did, which changes the rows.
    pub fn settle(&mut self, now: Instant) -> bool {
        let before = self.motions.len();
        self.motions.retain(|_, motion| !motion.at(now).1);
        self.motions.len() != before
    }
}

#[cfg(test)]
mod tests {
    use clickup::StatusKind;

    use super::*;
    use crate::features::board::fixtures::status_of_kind as status;

    /// The rows on screen of the groups of the tests.
    const ROWS: Range<usize> = 0..3;

    #[test]
    fn a_done_group_starts_closed_and_the_others_open() {
        let folds = GroupFolds::default();

        assert!(!folds.is_open(&status("done", StatusKind::Done)));
        assert!(folds.is_open(&status("doing", StatusKind::Custom)));
    }

    #[test]
    fn a_group_closing_shows_its_tasks_until_it_has_folded() {
        let doing = status("doing", StatusKind::Custom);
        let start = Instant::now();
        let mut folds = GroupFolds::default();

        folds.toggle(&doing, start, true, ROWS);
        let halfway = start + FOLD / 2;
        assert_eq!(folds.shown_rows(&doing), ROWS);
        assert!(!folds.settle(halfway));
        assert!(folds.settle(start + FOLD));
        assert!(folds.shown_rows(&doing).is_empty());
    }

    #[test]
    fn a_group_folds_on_the_way_and_ends_closed() {
        let doing = status("doing", StatusKind::Custom);
        let start = Instant::now();
        let mut folds = GroupFolds::default();

        folds.toggle(&doing, start, true, ROWS);
        let halfway = folds.folded(&doing, start + FOLD / 2);

        assert!(halfway > 0. && halfway < 1., "{halfway}");
        assert_eq!(folds.folded(&doing, start + FOLD), 1.);
    }

    #[test]
    fn a_group_folds_at_once_under_reduced_motion() {
        let doing = status("doing", StatusKind::Custom);
        let start = Instant::now();
        let mut folds = GroupFolds::default();

        folds.toggle(&doing, start, false, ROWS);

        assert!(!folds.is_moving());
        assert_eq!(folds.folded(&doing, start), 1.);
    }

    #[test]
    fn a_group_opened_again_while_closing_turns_back_from_where_it_was() {
        let doing = status("doing", StatusKind::Custom);
        let start = Instant::now();
        let mut folds = GroupFolds::default();
        folds.toggle(&doing, start, true, ROWS);
        let turn = start + FOLD / 4;
        let folded = folds.folded(&doing, turn);

        folds.toggle(&doing, turn, true, ROWS);

        assert_eq!(folds.folded(&doing, turn), folded);
        assert!(folds.is_open(&doing));
    }
}
