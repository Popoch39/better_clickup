//! The Filter of each List, kept for the Session: what its search holds and which criteria are
//! on, shared by the Board view and the List view of that List. Kept in memory only: ending the
//! Session, or showing another Workspace, drops every Filter, and nothing of it goes to ClickUp.

use std::collections::{HashMap, HashSet};

use gpui_kit::{App, AppContext as _, Entity};

use crate::fold::fold;

/// What the search and the criteria of a List keep of its Tasks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// The search as it was typed, which the field shows again.
    search: String,
    /// The search as names are matched against it: without the spaces around it, in lower case
    /// and without accents. Worked out once per change of the field, not per Task.
    folded_search: String,
    /// Whether only the Tasks the Authorized User is among the assignees of are kept.
    assigned_to_me: bool,
    overdue_only: bool,
    /// The Tasks created while the Filter left Tasks out, kept whatever it says until it next
    /// changes, so that a Task the user just created does not vanish under them.
    exempt: HashSet<String>,
}

impl Filter {
    /// The search as it was typed.
    pub fn search(&self) -> &str {
        &self.search
    }

    /// What the folded name of a Task must hold to be kept; empty for every Task.
    pub fn folded_search(&self) -> &str {
        &self.folded_search
    }

    /// Whether only the Tasks the Authorized User is among the assignees of are kept.
    pub fn assigned_to_me(&self) -> bool {
        self.assigned_to_me
    }

    /// Whether only the Tasks past their due date are kept.
    pub fn overdue_only(&self) -> bool {
        self.overdue_only
    }

    /// Takes in the search as typed. Tells whether what the Filter keeps changed: not for a
    /// space added around it, nor for a letter typed in another case.
    pub fn set_search(&mut self, search: &str) -> bool {
        if search != self.search {
            search.clone_into(&mut self.search);
        }
        let folded = fold(search.trim());
        if folded == self.folded_search {
            return false;
        }
        self.folded_search = folded;
        self.exempt.clear();
        true
    }

    /// Switches the Assigned to me criterion on, or off. Tells that what the Filter keeps
    /// changed, as every change does.
    pub fn toggle_assigned_to_me(&mut self) -> bool {
        self.assigned_to_me = !self.assigned_to_me;
        self.exempt.clear();
        true
    }

    /// Empties the search and switches every criterion off. Tells whether anything was set.
    pub fn clear(&mut self) -> bool {
        let was_set = *self != Self::default();
        *self = Self::default();
        was_set
    }

    /// Switches the Overdue criterion on, or off. Tells that what the Filter keeps changed, as
    /// [`Self::toggle_assigned_to_me`] does.
    pub fn toggle_overdue(&mut self) -> bool {
        self.overdue_only = !self.overdue_only;
        self.exempt.clear();
        true
    }

    /// Whether the Task `task_id` was created since the Filter last changed, which keeps it.
    pub fn is_exempt(&self, task_id: &str) -> bool {
        self.exempt.contains(task_id)
    }

    /// Keeps the Task `task_id`, just created, whatever the Filter says until it next changes.
    pub fn exempt(&mut self, task_id: &str) {
        self.exempt.insert(task_id.to_owned());
    }

    /// Follows the Task created under `local_id` to the id ClickUp gave it, `created_id`, or
    /// forgets it when ClickUp refused it.
    pub fn follow_creation(&mut self, local_id: &str, created_id: Option<&str>) {
        if self.exempt.remove(local_id)
            && let Some(created_id) = created_id
        {
            self.exempt.insert(created_id.to_owned());
        }
    }
}

/// Changes `filter` as `change` does, which tells whether what the Filter keeps changed: only
/// then are the views that follow it told, so that a keystroke keeping the same Tasks draws
/// nothing again.
pub fn change_filter(
    filter: &Entity<Filter>,
    cx: &mut App,
    change: impl FnOnce(&mut Filter) -> bool,
) {
    filter.update(cx, |filter, cx| {
        if change(filter) {
            cx.notify();
        }
    });
}

/// The Filter of each List opened in the Session, by the identifier of the List.
#[derive(Default)]
pub struct ListFilters {
    by_list: HashMap<String, Entity<Filter>>,
}

impl ListFilters {
    /// The Filter of the List `list_id`: as it was left, or empty for a List not opened yet.
    pub fn of(&mut self, list_id: &str, cx: &mut App) -> Entity<Filter> {
        if let Some(filter) = self.by_list.get(list_id) {
            return filter.clone();
        }
        let filter = cx.new(|_| Filter::default());
        self.by_list.insert(list_id.to_owned(), filter.clone());
        filter
    }
}
