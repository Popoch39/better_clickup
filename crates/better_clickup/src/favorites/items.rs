//! The Favorites of every Workspace, each Workspace its own, in the order they were marked.

use std::collections::BTreeMap;

use super::favorite::Favorite;

/// The Favorites, by the identifier of the Workspace they were marked in. A Workspace without
/// any has no entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct FavoriteItems {
    by_workspace: BTreeMap<String, Vec<Favorite>>,
}

impl FavoriteItems {
    /// The Favorites of the Workspace `workspace_id`, the first marked first.
    pub(super) fn of_workspace(&self, workspace_id: &str) -> &[Favorite] {
        self.by_workspace
            .get(workspace_id)
            .map_or(&[], Vec::as_slice)
    }

    /// Every Workspace that has Favorites, with them.
    pub(super) fn workspaces(&self) -> impl Iterator<Item = (&str, &[Favorite])> {
        self.by_workspace
            .iter()
            .map(|(workspace_id, favorites)| (workspace_id.as_str(), favorites.as_slice()))
    }

    /// Whether the Folder or the List `id` is a Favorite of the Workspace `workspace_id`.
    pub(super) fn contains(&self, workspace_id: &str, id: &str) -> bool {
        self.of_workspace(workspace_id)
            .iter()
            .any(|favorite| favorite.id() == id)
    }

    /// Marks `favorite` as a Favorite of the Workspace `workspace_id`, after the others, and
    /// tells whether it was not one already.
    pub(super) fn add(&mut self, workspace_id: &str, favorite: Favorite) -> bool {
        if self.contains(workspace_id, favorite.id()) {
            return false;
        }
        self.by_workspace
            .entry(workspace_id.to_owned())
            .or_default()
            .push(favorite);
        true
    }

    /// Takes the Folder or the List `id` out of the Favorites of the Workspace `workspace_id`,
    /// and tells whether it was one.
    pub(super) fn remove(&mut self, workspace_id: &str, id: &str) -> bool {
        let Some(favorites) = self.by_workspace.get_mut(workspace_id) else {
            return false;
        };
        let count = favorites.len();
        favorites.retain(|favorite| favorite.id() != id);
        let removed = favorites.len() != count;
        if favorites.is_empty() {
            self.by_workspace.remove(workspace_id);
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::FavoriteItems;
    use crate::favorites::Favorite;
    use crate::favorites::favorite::fixtures::{folder, list};

    const NORTHWIND: &str = "333";

    fn ids<'a>(items: &'a FavoriteItems, workspace_id: &str) -> Vec<&'a str> {
        items
            .of_workspace(workspace_id)
            .iter()
            .map(Favorite::id)
            .collect()
    }

    #[test]
    fn a_workspace_has_no_favorite_until_one_is_marked() {
        assert_eq!(ids(&FavoriteItems::default(), NORTHWIND), [] as [&str; 0]);
    }

    #[test]
    fn favorites_keep_the_order_they_were_marked_in() {
        let mut items = FavoriteItems::default();

        items.add(NORTHWIND, folder("JA_ELAMAP"));
        items.add(NORTHWIND, list("Sprint 14"));

        assert_eq!(ids(&items, NORTHWIND), ["JA_ELAMAP", "Sprint 14"]);
    }

    #[test]
    fn marking_a_favorite_again_keeps_it_once_in_its_place() {
        let mut items = FavoriteItems::default();
        items.add(NORTHWIND, folder("JA_ELAMAP"));
        items.add(NORTHWIND, list("Sprint 14"));

        let added = items.add(NORTHWIND, folder("JA_ELAMAP"));

        assert!(!added);
        assert_eq!(ids(&items, NORTHWIND), ["JA_ELAMAP", "Sprint 14"]);
    }

    #[test]
    fn tells_whether_a_folder_or_a_list_is_a_favorite() {
        let mut items = FavoriteItems::default();

        items.add(NORTHWIND, folder("JA_ELAMAP"));

        assert!(items.contains(NORTHWIND, "JA_ELAMAP"));
        assert!(!items.contains(NORTHWIND, "Molang"));
    }

    #[test]
    fn a_favorite_removed_is_no_longer_one() {
        let mut items = FavoriteItems::default();
        items.add(NORTHWIND, folder("JA_ELAMAP"));
        items.add(NORTHWIND, list("Sprint 14"));

        let removed = items.remove(NORTHWIND, "JA_ELAMAP");

        assert!(removed);
        assert_eq!(ids(&items, NORTHWIND), ["Sprint 14"]);
    }

    #[test]
    fn removing_what_is_not_a_favorite_changes_nothing() {
        let mut items = FavoriteItems::default();
        items.add(NORTHWIND, folder("JA_ELAMAP"));

        let removed = items.remove(NORTHWIND, "Molang");

        assert!(!removed);
        assert_eq!(ids(&items, NORTHWIND), ["JA_ELAMAP"]);
    }

    #[test]
    fn a_workspace_whose_last_favorite_is_removed_has_no_entry() {
        let mut items = FavoriteItems::default();
        items.add(NORTHWIND, folder("JA_ELAMAP"));

        items.remove(NORTHWIND, "JA_ELAMAP");

        assert_eq!(items, FavoriteItems::default());
    }

    #[test]
    fn the_favorites_of_another_workspace_are_not_those_of_this_one() {
        let mut items = FavoriteItems::default();
        items.add(NORTHWIND, folder("JA_ELAMAP"));
        items.add("444", list("Sprint 14"));

        assert_eq!(ids(&items, NORTHWIND), ["JA_ELAMAP"]);
        assert_eq!(ids(&items, "444"), ["Sprint 14"]);
        assert!(!items.contains("444", "JA_ELAMAP"));
    }
}
