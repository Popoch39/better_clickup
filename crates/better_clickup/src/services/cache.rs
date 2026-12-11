//! What the application keeps on disk between launches to show a board sooner: the
//! Attachments of the Tasks it read, and the covers it fitted. Everything here can be read again
//! from ClickUp, and all of it is deleted when the Session ends.

use std::path::PathBuf;

use gpui_kit::App;

use super::attachment_cache::AttachmentCache;
use super::images::CoverStore;

/// The folder of the application in the cache folder of the user.
const APPLICATION_FOLDER: &str = "better-clickup";
/// The folder of the covers in the folder of the application.
const COVERS_FOLDER: &str = "covers";

/// Reads what the last launches kept, and keeps what this one reads. Without a cache folder,
/// nothing outlives the launch.
pub fn install_caches(cx: &mut App) {
    let folder = cache_folder(|name| std::env::var(name).ok());
    AttachmentCache::install(folder.as_deref(), cx);
    if let Some(folder) = folder {
        CoverStore::install(folder.join(COVERS_FOLDER), cx);
    }
}

/// Deletes everything kept, in memory and on disk, as the Session it was read with ends.
pub fn clear_caches(cx: &mut App) {
    AttachmentCache::clear(cx);
    CoverStore::clear(cx);
}

/// The cache folder of the application, from the environment read through `lookup`:
/// `XDG_CACHE_HOME` when it is set, else the cache folder the system gives each user.
fn cache_folder(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
    let user_caches = set("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| system_cache_folder(set))?;
    Some(user_caches.join(APPLICATION_FOLDER))
}

/// Where the system keeps the caches of the user.
fn system_cache_folder(set: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        return set("LOCALAPPDATA").map(PathBuf::from);
    }
    let home = PathBuf::from(set("HOME")?);
    if cfg!(target_os = "macos") {
        Some(home.join("Library").join("Caches"))
    } else {
        Some(home.join(".cache"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(variables: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            variables
                .iter()
                .find(|(variable, _)| *variable == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn the_cache_folder_is_in_the_xdg_cache_home_when_it_is_set() {
        let folder = cache_folder(environment(&[
            ("XDG_CACHE_HOME", "/caches"),
            ("HOME", "/home/me"),
        ]));

        assert_eq!(folder, Some(PathBuf::from("/caches/better-clickup")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_cache_folder_is_in_the_home_of_the_user_otherwise() {
        let folder = cache_folder(environment(&[
            ("XDG_CACHE_HOME", " "),
            ("HOME", "/home/me"),
        ]));

        assert_eq!(
            folder,
            Some(PathBuf::from("/home/me/.cache/better-clickup"))
        );
    }

    #[test]
    fn there_is_no_cache_folder_when_the_environment_names_none() {
        assert_eq!(cache_folder(environment(&[])), None);
    }
}
