//! The cards of a column the Filter of the List just left out, kept while they fade out and fold
//! their place away, and those it just brought back, which rise in. Each settles after [`LEAVE`]:
//! a keystroke that changes the Filter again lets the cards already moving go on, instead of
//! starting them over.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use clickup::Task;

use crate::theme::motion::LEAVE;

#[derive(Default)]
pub struct FilterMotion {
    /// The Tasks of the column the Filter leaves out.
    hidden: HashSet<Arc<str>>,
    /// The Tasks at the Status of the column, kept or not; none until the column first follows
    /// the Filter, so that the Tasks it starts with do not count as coming in.
    at_status: Option<HashSet<Arc<str>>>,
    /// The Tasks it just left out whose cards still leave, with when they started to.
    leaving: Vec<(Arc<str>, Instant)>,
    /// The Tasks it just brought back whose cards still rise in, with when they started to.
    coming: Vec<(Arc<str>, Instant)>,
}

impl FilterMotion {
    /// Follows the Filter over the Tasks `at_status` of the column at `now`, `keeps` telling
    /// which it keeps, `shown` the Tasks whose cards showed until now: the card of a Task shown
    /// that it no longer keeps starts to leave, as does that of a Task that has just come to the
    /// Status, dropped there or moved by a Remote change, that it does not keep; that of a Task
    /// it hid and keeps again starts to come back, and the cards done moving settle. Returns
    /// whether any card started to move.
    pub fn follow(
        &mut self,
        at_status: &[&Task],
        keeps: impl Fn(&Task) -> bool,
        shown: &HashSet<&str>,
        now: Instant,
    ) -> bool {
        let moving = |since: &Instant| now.saturating_duration_since(*since) < LEAVE;
        let leaving = std::mem::take(&mut self.leaving);
        let coming = std::mem::take(&mut self.coming);
        let since = |moves: &[(Arc<str>, Instant)], id: &str| {
            moves
                .iter()
                .find(|(moved, since)| **moved == *id && moving(since))
                .map(|(_, since)| *since)
        };
        let before_at_status = self.at_status.take();
        let arrived = |id: &str| {
            before_at_status
                .as_ref()
                .is_some_and(|ids| !ids.contains(id))
        };
        let mut hidden = HashSet::new();
        let mut started = false;
        for task in at_status {
            let id = task.id.as_str();
            let kept = keeps(task);
            if !kept {
                hidden.insert(Arc::from(id));
            }
            // A card comes back once its Task was hidden, and leaves once its card showed or its
            // Task has just come to the Status.
            let (moves, before, starts) = if kept {
                (
                    &mut self.coming,
                    since(&coming, id),
                    self.hidden.contains(id),
                )
            } else {
                let starts = shown.contains(id) || arrived(id);
                (&mut self.leaving, since(&leaving, id), starts)
            };
            match (before, starts) {
                (Some(start), _) => moves.push((Arc::from(id), start)),
                (None, true) => {
                    moves.push((Arc::from(id), now));
                    started = true;
                }
                (None, false) => {}
            }
        }
        self.hidden = hidden;
        self.at_status = Some(
            at_status
                .iter()
                .map(|task| Arc::from(task.id.as_str()))
                .collect(),
        );
        started
    }

    /// Whether the card of the Task `task_id` leaves the column.
    pub fn is_leaving(&self, task_id: &str) -> bool {
        self.leaving.iter().any(|(id, _)| **id == *task_id)
    }

    /// The Tasks whose cards come back into the column.
    pub fn coming(&self) -> impl Iterator<Item = &Arc<str>> {
        self.coming.iter().map(|(id, _)| id)
    }
}
