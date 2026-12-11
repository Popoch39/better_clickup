//! The changes already told, so that a delivery ClickUp repeats, or the `taskUpdated` it sends
//! alongside a more specific event, makes no second Change notice.

use std::collections::{HashMap, VecDeque};

use clickup::ChangeKind;

/// How many changes are remembered: far more than ClickUp can be retrying at once.
const REMEMBERED_CHANGES: usize = 10_000;

/// The changes told recently, each by the webhook that delivered it and the id ClickUp gave the
/// change (the id of a history item), with the kinds of notice it was told as.
#[derive(Default)]
pub(crate) struct DeliveryLog {
    told: HashMap<String, Vec<ChangeKind>>,
    /// The keys of `told`, oldest first, to forget the oldest.
    order: VecDeque<String>,
}

impl DeliveryLog {
    /// Records that the changes `change_ids` delivered by `webhook_id` are told as `kind`, and
    /// returns whether a notice is due. None is when each change was told as `kind` already
    /// (ClickUp repeats a delivery), or, for [`ChangeKind::TaskChanged`], as any kind (ClickUp
    /// sends `taskUpdated` alongside the more specific event).
    pub(crate) fn record(
        &mut self,
        webhook_id: &str,
        kind: ChangeKind,
        change_ids: &[String],
    ) -> bool {
        let keys: Vec<String> = change_ids
            .iter()
            .map(|change_id| format!("{webhook_id}:{change_id}"))
            .collect();
        let due = keys.iter().any(|key| !self.has_told(key, kind));
        for key in keys {
            self.remember(key, kind);
        }
        due
    }

    /// Whether the change `key` was told in a way that makes a notice of `kind` redundant.
    fn has_told(&self, key: &str, kind: ChangeKind) -> bool {
        self.told
            .get(key)
            .is_some_and(|kinds| kind == ChangeKind::TaskChanged || kinds.contains(&kind))
    }

    fn remember(&mut self, key: String, kind: ChangeKind) {
        if let Some(kinds) = self.told.get_mut(&key) {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
            return;
        }
        if self.order.len() == REMEMBERED_CHANGES
            && let Some(oldest) = self.order.pop_front()
        {
            self.told.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.told.insert(key, vec![kind]);
    }
}
