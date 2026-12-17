//! The Tasks and the Lists opened most recently in the Session, however they were opened, for
//! the Command palette to offer before anything is typed. Kept in memory only: ending the
//! Session drops them.

use super::selection::SelectedList;

/// How many Tasks, and how many Lists, are remembered at most. More than the palette shows, so
/// that it still has some to show once the Tasks gone from the index are left out.
const MAX_REMEMBERED: usize = 20;

/// The Tasks whose drawer opened and the Lists whose Board view opened, the most recent first,
/// each once.
#[derive(Default)]
pub struct RecentItems {
    /// By identifier.
    tasks: Vec<Recent<String>>,
    lists: Vec<Recent<SelectedList>>,
}

/// Something opened while the Workspace `workspace_id` was the one shown.
struct Recent<T> {
    workspace_id: String,
    item: T,
}

impl RecentItems {
    /// Notes that the drawer of the Task `task_id` opened while `workspace_id` was shown.
    pub fn remember_task(&mut self, workspace_id: &str, task_id: &str) {
        self.tasks.retain(|recent| recent.item != task_id);
        remember(&mut self.tasks, workspace_id, task_id.to_owned());
    }

    /// Notes that the Board view of `list` opened while `workspace_id` was shown.
    pub fn remember_list(&mut self, workspace_id: &str, list: &SelectedList) {
        self.lists
            .retain(|recent| recent.item.list.id != list.list.id);
        remember(&mut self.lists, workspace_id, list.clone());
    }

    /// The Tasks opened while `workspace_id` was shown, by identifier, the most recent first.
    pub fn tasks<'a>(&'a self, workspace_id: &'a str) -> impl Iterator<Item = &'a str> {
        of_workspace(&self.tasks, workspace_id).map(String::as_str)
    }

    /// The Lists opened while `workspace_id` was shown, the most recent first.
    pub fn lists<'a>(&'a self, workspace_id: &'a str) -> impl Iterator<Item = &'a SelectedList> {
        of_workspace(&self.lists, workspace_id)
    }
}

/// Puts `item` first in `recent`, which forgets what was opened longest ago past its size.
fn remember<T>(recent: &mut Vec<Recent<T>>, workspace_id: &str, item: T) {
    let entry = Recent {
        workspace_id: workspace_id.to_owned(),
        item,
    };
    recent.insert(0, entry);
    recent.truncate(MAX_REMEMBERED);
}

/// The items of `recent` opened while `workspace_id` was shown, in their order.
fn of_workspace<'a, T>(
    recent: &'a [Recent<T>],
    workspace_id: &'a str,
) -> impl Iterator<Item = &'a T> {
    recent
        .iter()
        .filter(move |recent| recent.workspace_id == workspace_id)
        .map(|recent| &recent.item)
}

#[cfg(test)]
mod tests {
    use clickup::List;

    use super::RecentItems;
    use crate::session::SelectedList;

    const NORTHWIND: &str = "333";

    fn list(id: &str) -> SelectedList {
        SelectedList {
            list: List {
                id: id.to_owned(),
                name: format!("List {id}"),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: None,
        }
    }

    fn tasks<'a>(recent: &'a RecentItems, workspace_id: &'a str) -> Vec<&'a str> {
        recent.tasks(workspace_id).collect()
    }

    fn list_ids<'a>(recent: &'a RecentItems, workspace_id: &'a str) -> Vec<&'a str> {
        recent
            .lists(workspace_id)
            .map(|selected| selected.list.id.as_str())
            .collect()
    }

    #[test]
    fn nothing_is_recent_until_something_is_opened() {
        let recent = RecentItems::default();

        assert_eq!(tasks(&recent, NORTHWIND), [] as [&str; 0]);
        assert_eq!(list_ids(&recent, NORTHWIND), [] as [&str; 0]);
    }

    #[test]
    fn the_task_opened_last_comes_first() {
        let mut recent = RecentItems::default();

        recent.remember_task(NORTHWIND, "9hx");
        recent.remember_task(NORTHWIND, "9hy");
        recent.remember_task(NORTHWIND, "9hz");

        assert_eq!(tasks(&recent, NORTHWIND), ["9hz", "9hy", "9hx"]);
    }

    #[test]
    fn the_list_opened_last_comes_first() {
        let mut recent = RecentItems::default();

        recent.remember_list(NORTHWIND, &list("900"));
        recent.remember_list(NORTHWIND, &list("901"));

        assert_eq!(list_ids(&recent, NORTHWIND), ["901", "900"]);
    }

    #[test]
    fn a_task_opened_again_moves_first_and_shows_once() {
        let mut recent = RecentItems::default();
        recent.remember_task(NORTHWIND, "9hx");
        recent.remember_task(NORTHWIND, "9hy");

        recent.remember_task(NORTHWIND, "9hx");

        assert_eq!(tasks(&recent, NORTHWIND), ["9hx", "9hy"]);
    }

    #[test]
    fn a_list_opened_again_moves_first_and_shows_once() {
        let mut recent = RecentItems::default();
        recent.remember_list(NORTHWIND, &list("900"));
        recent.remember_list(NORTHWIND, &list("901"));

        recent.remember_list(NORTHWIND, &list("900"));

        assert_eq!(list_ids(&recent, NORTHWIND), ["900", "901"]);
    }

    #[test]
    fn a_list_opened_again_shows_as_it_was_opened_last() {
        let mut recent = RecentItems::default();
        recent.remember_list(NORTHWIND, &list("900"));
        let renamed = SelectedList {
            list: List {
                id: "900".to_owned(),
                name: "Sprint 15".to_owned(),
                color: None,
            },
            ..list("900")
        };

        recent.remember_list(NORTHWIND, &renamed);

        assert_eq!(recent.lists(NORTHWIND).collect::<Vec<_>>(), [&renamed]);
    }

    #[test]
    fn remembers_the_twenty_tasks_and_lists_opened_last() {
        let mut recent = RecentItems::default();

        for number in 0..25 {
            recent.remember_task(NORTHWIND, &number.to_string());
            recent.remember_list(NORTHWIND, &list(&number.to_string()));
        }

        let expected: Vec<String> = (5..25).rev().map(|number| number.to_string()).collect();
        assert_eq!(tasks(&recent, NORTHWIND), expected);
        assert_eq!(list_ids(&recent, NORTHWIND), expected);
    }

    #[test]
    fn what_was_opened_in_another_workspace_is_not_recent_in_this_one() {
        let mut recent = RecentItems::default();
        recent.remember_task(NORTHWIND, "9hx");
        recent.remember_list(NORTHWIND, &list("900"));
        recent.remember_task("444", "8aa");
        recent.remember_list("444", &list("800"));

        assert_eq!(tasks(&recent, NORTHWIND), ["9hx"]);
        assert_eq!(list_ids(&recent, NORTHWIND), ["900"]);
        assert_eq!(tasks(&recent, "444"), ["8aa"]);
        assert_eq!(list_ids(&recent, "444"), ["800"]);
    }
}
