//! The cards of a column, or the rows of the List view, the Filter of the List just left out,
//! kept while they fade out and fold their place away, and those it just brought back, which fade
//! in. A change of the Filter turns a card already moving back from where it stands: a card
//! halfway out that the Filter keeps again fades in from the opacity it had, and opens its place
//! again from the height it had, rather than starting over.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clickup::Task;
use gpui_kit::ListState;

use crate::theme::motion::{EASE, LEAVE, QUICK};

/// How long a card the Filter leaves out takes to fade out, or one it brings back to fade in.
pub const FADE: Duration = QUICK;
/// How long the place of a card the Filter leaves out takes to fold away, the cards after it
/// closing the gap; as long for a card turned back to open its place again.
pub const FOLD: Duration = LEAVE;

/// How a card the Filter moves shows at one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    /// From 0, gone, to 1.
    pub opacity: f32,
    /// How far its place is folded away, from 0 (whole) to 1 (gone).
    pub folded: f32,
}

impl Presence {
    /// A card the Filter does not move.
    pub const WHOLE: Self = Self {
        opacity: 1.,
        folded: 0.,
    };
}

/// One value easing from `from` to `to` over `duration` since `start`, on the design's curve.
#[derive(Clone, Copy, Debug)]
struct Eased {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Eased {
    fn new(from: f32, to: f32, start: Instant, duration: Duration) -> Self {
        Self {
            from,
            to,
            start,
            duration,
        }
    }

    fn progress(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        (elapsed / self.duration.as_secs_f32()).min(1.)
    }

    fn at(&self, now: Instant) -> f32 {
        let progress = self.progress(now);
        if progress >= 1. {
            return self.to;
        }
        self.from + (self.to - self.from) * EASE.sample(progress)
    }

    fn is_done(&self, now: Instant) -> bool {
        self.progress(now) >= 1.
    }

    /// The same value easing to `to` from where it stands at `now`.
    fn towards(self, to: f32, now: Instant) -> Self {
        Self::new(self.at(now), to, now, self.duration)
    }
}

/// A card moving out as the Filter left its Task out, or in as it kept it again.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    opacity: Eased,
    folded: Eased,
}

impl Move {
    /// A card that showed, leaving from `now`: it fades out, and its place folds away a little
    /// slower.
    fn leaving(now: Instant) -> Self {
        Self {
            opacity: Eased::new(1., 0., now, FADE),
            folded: Eased::new(0., 1., now, FOLD),
        }
    }

    /// A card that no longer showed, coming back from `now`: its place opens at once, as nothing
    /// knows its height yet, and it fades in.
    fn coming(now: Instant) -> Self {
        Self {
            opacity: Eased::new(0., 1., now, FADE),
            folded: Eased::new(0., 0., now, FOLD),
        }
    }

    /// The card turned back at `now`, from where it stands: out when it `leaves`, in otherwise.
    fn turned(self, leaves: bool, now: Instant) -> Self {
        let (opacity, folded) = if leaves { (0., 1.) } else { (1., 0.) };
        Self {
            opacity: self.opacity.towards(opacity, now),
            folded: self.folded.towards(folded, now),
        }
    }

    fn is_leaving(&self) -> bool {
        self.opacity.to == 0.
    }

    fn is_done(&self, now: Instant) -> bool {
        self.opacity.is_done(now) && self.folded.is_done(now)
    }

    fn at(&self, now: Instant) -> Presence {
        Presence {
            opacity: self.opacity.at(now),
            folded: self.folded.at(now),
        }
    }
}

/// The cards moving as the Filter changed, by the id of their Task, as one frame draws them.
/// Cheap to clone: a view hands it to the closure that draws its list.
#[derive(Clone, Default)]
pub struct Moving(Rc<HashMap<Arc<str>, Move>>);

impl Moving {
    /// How the card of the Task `task_id` shows at `now`; none for a card the Filter does not
    /// move.
    pub fn presence(&self, task_id: &str, now: Instant) -> Option<Presence> {
        self.0.get(task_id).map(|moved| moved.at(now))
    }

    /// Whether a card still moves at `now`.
    pub fn is_moving(&self, now: Instant) -> bool {
        self.0.values().any(|moved| !moved.is_done(now))
    }
}

/// The indexes of the items of `list` on screen as it was last drawn, from the first, shown in
/// part or whole. The Filter folds away only the cards and the rows there: folding those off
/// screen too would have the list draw ever more of them as they shrink, up to every one the
/// search leaves out on the last frames.
pub fn on_screen(list: &ListState) -> impl Iterator<Item = usize> + '_ {
    let first = list.logical_scroll_top().item_ix;
    (first..list.item_count())
        .take_while(|&index| list.item_is_below_viewport(index) == Some(false))
}

#[derive(Default)]
pub struct FilterMotion {
    /// The Tasks the Filter left out at the last change it was followed over.
    hidden: HashSet<Arc<str>>,
    /// The Tasks it was followed over at the last change; none until it first is, so that the
    /// Tasks it starts with do not count as coming.
    known: Option<HashSet<Arc<str>>>,
    moving: Moving,
}

impl FilterMotion {
    /// Follows the Filter over `tasks` at `now`, `keeps` telling which it keeps, `shown` the
    /// Tasks whose cards showed until now: the card of a Task shown that it no longer keeps
    /// starts to leave, as does that of a Task that has just come among `tasks`, dropped in a
    /// column or moved there by a Remote change, that it does not keep; that of a Task it hid
    /// and keeps again comes back; a card moving one way that the change sends the other turns
    /// back from where it stands; and the cards done moving settle. Nothing moves unless it
    /// `animates`. Returns whether any card started or turned.
    pub fn follow(
        &mut self,
        tasks: &[&Task],
        keeps: impl Fn(&Task) -> bool,
        shown: &HashSet<&str>,
        now: Instant,
        animates: bool,
    ) -> bool {
        let known = self.known.take();
        let mut moves = HashMap::new();
        let mut hidden = HashSet::new();
        let mut started = false;
        for task in tasks {
            let id: Arc<str> = Arc::from(task.id.as_str());
            let kept = keeps(task);
            let came =
                shown.contains(&*id) || known.as_ref().is_some_and(|ids| !ids.contains(&*id));
            let (moved, starts) = self.next_move(&id, kept, came, now);
            started |= starts;
            if let Some(moved) = moved.filter(|_| animates) {
                moves.insert(id.clone(), moved);
            }
            if !kept {
                hidden.insert(id);
            }
        }
        self.hidden = hidden;
        self.known = Some(
            tasks
                .iter()
                .map(|task| Arc::from(task.id.as_str()))
                .collect(),
        );
        self.moving = Moving(Rc::new(moves));
        started && animates
    }

    /// How the card of the Task `id` moves from `now` as the Filter `kept` it or not, `came`
    /// telling whether it showed or has just come; and whether it starts or turns.
    fn next_move(&self, id: &str, kept: bool, came: bool, now: Instant) -> (Option<Move>, bool) {
        let moving = self.moving.0.get(id).filter(|moved| !moved.is_done(now));
        match moving {
            Some(moved) if moved.is_leaving() == kept => (Some(moved.turned(!kept, now)), true),
            Some(moved) => (Some(*moved), false),
            None if kept && self.hidden.contains(id) => (Some(Move::coming(now)), true),
            None if !kept && came => (Some(Move::leaving(now)), true),
            None => (None, false),
        }
    }

    /// Whether the card of the Task `task_id` leaves, faded out by the Filter.
    pub fn is_leaving(&self, task_id: &str) -> bool {
        self.moving.0.get(task_id).is_some_and(Move::is_leaving)
    }

    /// The cards moving, to draw them.
    pub fn moving(&self) -> Moving {
        self.moving.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::task;

    /// A column of the Tasks "a" and "b", whose cards both show.
    fn column() -> [Task; 2] {
        [task("a", "to do", 0.), task("b", "to do", 1.)]
    }

    /// Follows the Filter over [`column`] at `now`, keeping the Tasks of `kept`, as the cards
    /// of `shown` show.
    fn follow(motion: &mut FilterMotion, kept: &[&str], shown: &[&str], now: Instant) -> bool {
        let tasks = column();
        let tasks: Vec<&Task> = tasks.iter().collect();
        let shown: HashSet<&str> = shown.iter().copied().collect();
        motion.follow(
            &tasks,
            |task| kept.contains(&task.id.as_str()),
            &shown,
            now,
            true,
        )
    }

    fn presence_of_b(motion: &FilterMotion, now: Instant) -> Presence {
        motion
            .moving()
            .presence("b", now)
            .expect("the card of b moves")
    }

    /// The motion of a column whose card "b" the Filter left out at `start`.
    fn b_left_out(start: Instant) -> FilterMotion {
        let mut motion = FilterMotion::default();
        follow(&mut motion, &["a", "b"], &["a", "b"], start);
        follow(&mut motion, &["a"], &["a", "b"], start);
        motion
    }

    #[test]
    fn a_card_left_out_fades_out_before_its_place_has_folded_away() {
        let start = Instant::now();
        let motion = b_left_out(start);

        let faded = presence_of_b(&motion, start + FADE);

        assert_eq!(faded.opacity, 0.);
        assert!(faded.folded < 1., "{faded:?}");
    }

    #[test]
    fn a_card_kept_again_halfway_out_fades_in_from_the_opacity_it_had() {
        let start = Instant::now();
        let mut motion = b_left_out(start);
        let turn = start + FADE / 3;
        let before = presence_of_b(&motion, turn);

        follow(&mut motion, &["a", "b"], &["a"], turn);

        assert_eq!(presence_of_b(&motion, turn), before);
        assert!(presence_of_b(&motion, turn + FADE / 4).opacity > before.opacity);
    }

    #[test]
    fn a_card_kept_again_halfway_out_ends_whole() {
        let start = Instant::now();
        let mut motion = b_left_out(start);
        let turn = start + FADE / 3;

        follow(&mut motion, &["a", "b"], &["a"], turn);

        let settled = presence_of_b(&motion, turn + FOLD);
        assert_eq!(
            settled,
            Presence {
                opacity: 1.,
                folded: 0.
            }
        );
    }

    #[test]
    fn a_card_kept_again_once_gone_fades_in_from_nothing_in_its_whole_place() {
        let start = Instant::now();
        let mut motion = b_left_out(start);
        let later = start + FOLD * 2;
        follow(&mut motion, &["a"], &["a"], later);

        follow(&mut motion, &["a", "b"], &["a"], later);

        let coming = presence_of_b(&motion, later);
        assert_eq!(
            coming,
            Presence {
                opacity: 0.,
                folded: 0.
            }
        );
    }

    #[test]
    fn a_card_left_out_is_done_moving_once_its_place_has_folded_away() {
        let start = Instant::now();
        let motion = b_left_out(start);

        assert!(motion.moving().is_moving(start + FADE));
        assert!(!motion.moving().is_moving(start + FOLD));
    }

    #[test]
    fn nothing_moves_under_reduced_motion() {
        let start = Instant::now();
        let mut motion = FilterMotion::default();
        let tasks = column();
        let tasks: Vec<&Task> = tasks.iter().collect();
        let shown: HashSet<&str> = ["a", "b"].into_iter().collect();

        let started = motion.follow(&tasks, |task| task.id == "a", &shown, start, false);

        assert!(!started);
        assert!(!motion.is_leaving("b"));
    }
}
