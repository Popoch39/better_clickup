//! How the requests of one change made to several Tasks at once fare, or of its undo: ClickUp
//! answers each Task apart, and the Tasks it refused are told together, with how many they are,
//! once it has answered them all.

use std::collections::HashMap;

use clickup::Error;

use crate::features::board::Notice;

/// Names the tally of one change made to several Tasks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TallyId(u64);

/// The tallies of the changes of several Tasks whose requests ClickUp has not all answered.
#[derive(Default)]
pub struct BulkTallies {
    tallies: HashMap<TallyId, Tally>,
    count: u64,
}

#[derive(Default)]
struct Tally {
    /// Whether the change undoes an earlier one.
    undoing: bool,
    sent: usize,
    answered: usize,
    failed: usize,
    /// Why ClickUp refused the first Task it refused.
    error: Option<Error>,
}

impl BulkTallies {
    /// Starts the tally of a change of several Tasks, which undoes an earlier one when
    /// `undoing`.
    pub fn start(&mut self, undoing: bool) -> TallyId {
        self.count += 1;
        let id = TallyId(self.count);
        let tally = Tally {
            undoing,
            ..Tally::default()
        };
        self.tallies.insert(id, tally);
        id
    }

    /// Counts one more request of the change `id` sent to ClickUp.
    pub fn sent(&mut self, id: TallyId) {
        if let Some(tally) = self.tallies.get_mut(&id) {
            tally.sent += 1;
        }
    }

    /// Forgets the change `id` when none of its requests was sent: nothing will answer it.
    pub fn forget_unsent(&mut self, id: TallyId) {
        if self.tallies.get(&id).is_some_and(|tally| tally.sent == 0) {
            self.tallies.remove(&id);
        }
    }

    /// Takes in ClickUp's answer to one request of the change `id`. Once every request is
    /// answered, returns the notice that tells how many Tasks ClickUp refused, if it refused any.
    pub fn answered(&mut self, id: TallyId, result: Result<(), Error>) -> Option<Notice> {
        let tally = self.tallies.get_mut(&id)?;
        tally.answered += 1;
        if let Err(error) = result {
            tally.failed += 1;
            tally.error.get_or_insert(error);
        }
        if tally.answered < tally.sent {
            return None;
        }
        let tally = self.tallies.remove(&id)?;
        Some(Notice::BulkChangeRefused {
            failed: tally.failed,
            total: tally.sent,
            undoing: tally.undoing,
            error: tally.error?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A change of three Tasks, all sent.
    fn three_sent(tallies: &mut BulkTallies) -> TallyId {
        let id = tallies.start(false);
        for _ in 0..3 {
            tallies.sent(id);
        }
        id
    }

    /// The Tasks refused out of how many, as the notice tells them.
    fn refused(notice: Option<Notice>) -> Option<(usize, usize, bool)> {
        match notice {
            Some(Notice::BulkChangeRefused {
                failed,
                total,
                undoing,
                ..
            }) => Some((failed, total, undoing)),
            _ => None,
        }
    }

    #[test]
    fn a_refusal_is_told_with_its_count_once_every_task_is_answered() {
        let mut tallies = BulkTallies::default();
        let id = three_sent(&mut tallies);

        let first = tallies.answered(id, Err(Error::Unauthorized));
        let second = tallies.answered(id, Ok(()));
        let last = tallies.answered(id, Ok(()));

        assert!(first.is_none() && second.is_none());
        assert_eq!(refused(last), Some((1, 3, false)));
    }

    #[test]
    fn a_change_clickup_took_whole_tells_nothing() {
        let mut tallies = BulkTallies::default();
        let id = three_sent(&mut tallies);

        let told: Vec<_> = (0..3).map(|_| tallies.answered(id, Ok(()))).collect();

        assert!(told.iter().all(Option::is_none));
    }

    #[test]
    fn a_refused_undo_is_told_as_one() {
        let mut tallies = BulkTallies::default();
        let id = tallies.start(true);
        tallies.sent(id);

        let told = tallies.answered(id, Err(Error::Unauthorized));

        assert_eq!(refused(told), Some((1, 1, true)));
    }
}
