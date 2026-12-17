//! Payloads of the Checklists of a Task.

use serde::{Deserialize, Serialize};

use super::{Id, OrderIndex};
use crate::model::{Checklist, ChecklistItem};

/// Body of `PUT /v2/checklist/{checklist_id}/checklist_item/{checklist_item_id}` that ticks
/// the item off, or unticks it. ClickUp answers it with the whole Checklist.
#[derive(Serialize)]
pub(crate) struct ChecklistItemRequest {
    pub(crate) resolved: bool,
}

/// The answer to a change of a Checklist item: the Checklist after it.
#[derive(Deserialize)]
pub(crate) struct ChecklistEnvelope {
    pub(crate) checklist: WireChecklist,
}

/// A Checklist, as a Task carries it.
#[derive(Deserialize)]
pub(crate) struct WireChecklist {
    id: Id,
    name: Option<String>,
    orderindex: Option<OrderIndex>,
    items: Option<Vec<WireChecklistItem>>,
}

/// An item of a Checklist, with the items nested in it.
#[derive(Deserialize)]
struct WireChecklistItem {
    id: Id,
    name: Option<String>,
    resolved: Option<bool>,
    orderindex: Option<OrderIndex>,
    children: Option<Vec<WireChecklistItem>>,
}

impl WireChecklist {
    /// Place of the Checklist among those of its Task; one without a place comes last.
    pub(crate) fn order_index(&self) -> f64 {
        OrderIndex::value_or_last(self.orderindex.as_ref())
    }
}

impl From<WireChecklist> for Checklist {
    fn from(checklist: WireChecklist) -> Self {
        let mut items = Vec::new();
        flatten(checklist.items.unwrap_or_default(), 0, &mut items);
        Self {
            id: checklist.id.into(),
            name: checklist.name.unwrap_or_default(),
            items,
        }
    }
}

/// Pushes `wire_items`, at the depth `depth`, onto `items` in their order, each followed by
/// the items nested in it.
fn flatten(mut wire_items: Vec<WireChecklistItem>, depth: usize, items: &mut Vec<ChecklistItem>) {
    // Stable, so items at the same place keep the order ClickUp sent them in.
    wire_items.sort_by(|a, b| {
        OrderIndex::value_or_last(a.orderindex.as_ref())
            .total_cmp(&OrderIndex::value_or_last(b.orderindex.as_ref()))
    });
    for item in wire_items {
        items.push(ChecklistItem {
            id: item.id.into(),
            name: item.name.unwrap_or_default(),
            resolved: item.resolved.unwrap_or(false),
            depth,
        });
        flatten(item.children.unwrap_or_default(), depth + 1, items);
    }
}
