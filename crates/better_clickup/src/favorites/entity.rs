//! The entity of the Favorites, one for the application: the sidebar and the Command palette read
//! it, and the sidebar changes it. Each change is written to the file off the UI thread.

use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, Context, Entity, Global, Task};

use super::favorite::Favorite;
use super::file::{encode, favorites_file, read_favorites};
use super::items::FavoriteItems;
use crate::services::write_atomically;

pub struct Favorites {
    items: FavoriteItems,
    /// Where the Favorites are kept across launches; nowhere without a configuration folder.
    file: Option<PathBuf>,
    /// The write of the file in flight. A newer write replaces it.
    save: Option<Task<()>>,
}

/// The Favorites of the application.
struct GlobalFavorites(Entity<Favorites>);

impl Global for GlobalFavorites {}

impl Favorites {
    /// Starts the Favorites with what their file kept, once, at startup. A file that is missing
    /// or does not read starts them empty.
    pub fn install(cx: &mut App) {
        let file = favorites_file(|name| std::env::var(name).ok());
        Self::install_from(file, cx);
    }

    /// Starts the Favorites with what `file` kept, and keeps their changes in it.
    fn install_from(file: Option<PathBuf>, cx: &mut App) -> Entity<Self> {
        let items = file.as_deref().map(read_favorites).unwrap_or_default();
        let favorites = cx.new(|_| Self {
            items,
            file,
            save: None,
        });
        cx.set_global(GlobalFavorites(favorites.clone()));
        favorites
    }

    /// The Favorites of the application. Where they were not installed, as in a test, they
    /// start empty and are kept nowhere.
    pub fn global(cx: &mut App) -> Entity<Self> {
        match cx.try_global::<GlobalFavorites>() {
            Some(GlobalFavorites(favorites)) => favorites.clone(),
            None => Self::install_from(None, cx),
        }
    }

    /// The Favorites of the Workspace `workspace_id`, the first marked first, as they were
    /// marked.
    pub fn of_workspace(&self, workspace_id: &str) -> &[Favorite] {
        self.items.of_workspace(workspace_id)
    }

    /// Whether the Folder or the List `id` is a Favorite of the Workspace `workspace_id`.
    pub fn contains(&self, workspace_id: &str, id: &str) -> bool {
        self.items.contains(workspace_id, id)
    }

    /// Marks `favorite` as a Favorite of the Workspace `workspace_id`, or takes it out of them
    /// when it is one, and keeps that.
    pub fn toggle(&mut self, workspace_id: &str, favorite: Favorite, cx: &mut Context<Self>) {
        if !self.items.remove(workspace_id, favorite.id()) {
            self.items.add(workspace_id, favorite);
        }
        self.save(cx);
        cx.notify();
    }

    /// Writes the Favorites to the file off the UI thread, in place of a write in flight.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let content = encode(&self.items);
        self.save = Some(cx.background_spawn(async move {
            if let Err(error) = write_atomically(&file, &content) {
                eprintln!(
                    "Could not keep the Favorites in {}: {error}",
                    file.display()
                );
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::favorites::favorite::fixtures::{folder, list};
    use crate::services::TestFolder;

    const NORTHWIND: &str = "333";

    fn ids(favorites: &Favorites) -> Vec<String> {
        favorites
            .of_workspace(NORTHWIND)
            .iter()
            .map(|favorite| favorite.id().to_owned())
            .collect()
    }

    #[test]
    fn toggling_a_folder_marks_it_then_takes_it_out() {
        let mut cx = TestAppContext::single();
        let favorites = cx.update(Favorites::global);

        favorites.update(&mut cx, |favorites, cx| {
            favorites.toggle(NORTHWIND, folder("JA_ELAMAP"), cx);
        });
        assert!(favorites.read_with(&cx, |favorites, _| {
            favorites.contains(NORTHWIND, "JA_ELAMAP")
        }));

        favorites.update(&mut cx, |favorites, cx| {
            favorites.toggle(NORTHWIND, folder("JA_ELAMAP"), cx);
        });
        assert!(!favorites.read_with(&cx, |favorites, _| {
            favorites.contains(NORTHWIND, "JA_ELAMAP")
        }));
    }

    #[test]
    fn the_next_launch_has_the_favorites_the_user_marked() {
        let folder_of_test = TestFolder::new("favorites-next-launch");
        let file = folder_of_test.path().join("favorites.json");
        let mut cx = TestAppContext::single();
        let favorites = cx.update(|cx| Favorites::install_from(Some(file.clone()), cx));

        favorites.update(&mut cx, |favorites, cx| {
            favorites.toggle(NORTHWIND, folder("JA_ELAMAP"), cx);
            favorites.toggle(NORTHWIND, list("Sprint 14"), cx);
        });
        cx.run_until_parked();

        let next_launch = TestAppContext::single();
        let kept = next_launch.update(|cx| ids(Favorites::install_from(Some(file), cx).read(cx)));
        assert_eq!(kept, ["JA_ELAMAP", "Sprint 14"]);
    }
}
