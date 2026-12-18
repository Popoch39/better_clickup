//! The file the Favorites are kept in: where it lies, and what it holds, as JSON. A file that is
//! missing or does not read holds no Favorite; a Favorite it holds that does not read is left
//! out, and the others kept.

use std::path::{Path, PathBuf};

use clickup::List;
use serde_json::{Map, Value, json};

use super::favorite::{Favorite, FavoriteFolder, FavoriteList};
use super::items::FavoriteItems;
use crate::services::config_folder;

const FILE_NAME: &str = "favorites.json";
/// The key of the Favorites, by Workspace.
const WORKSPACES_KEY: &str = "workspaces";
/// The keys of a Favorite, and the values of its kind.
const KIND_KEY: &str = "kind";
const FOLDER: &str = "folder";
const LIST: &str = "list";
const ID_KEY: &str = "id";
const NAME_KEY: &str = "name";
const COLOR_KEY: &str = "color";
const SPACE_ID_KEY: &str = "space_id";
const SPACE_NAME_KEY: &str = "space_name";
const FOLDER_NAME_KEY: &str = "folder_name";

/// The file of the Favorites, from the environment read through `lookup`; none when the
/// environment names no configuration folder.
pub(super) fn favorites_file(lookup: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    config_folder(lookup).map(|folder| folder.join(FILE_NAME))
}

/// What `file` keeps; no Favorite when it is missing or does not read.
pub(super) fn read_favorites(file: &Path) -> FavoriteItems {
    std::fs::read(file)
        .map(|content| decode(&content))
        .unwrap_or_default()
}

/// The Favorites `content` holds, but for those that do not read.
pub(super) fn decode(content: &[u8]) -> FavoriteItems {
    let mut items = FavoriteItems::default();
    let Ok(value) = serde_json::from_slice::<Value>(content) else {
        return items;
    };
    let Some(workspaces) = value.get(WORKSPACES_KEY).and_then(Value::as_object) else {
        return items;
    };
    for (workspace_id, favorites) in workspaces {
        let favorites = favorites.as_array().map_or(&[][..], Vec::as_slice);
        for favorite in favorites.iter().filter_map(decode_favorite) {
            items.add(workspace_id, favorite);
        }
    }
    items
}

/// `items`, as the file keeps them.
pub(super) fn encode(items: &FavoriteItems) -> Vec<u8> {
    let workspaces: Map<String, Value> = items
        .workspaces()
        .map(|(workspace_id, favorites)| {
            let favorites = favorites.iter().map(encode_favorite).collect();
            (workspace_id.to_owned(), Value::Array(favorites))
        })
        .collect();
    let content = json!({ WORKSPACES_KEY: workspaces });
    // A JSON value built here always serializes.
    serde_json::to_vec_pretty(&content).unwrap_or_default()
}

fn encode_favorite(favorite: &Favorite) -> Value {
    match favorite {
        Favorite::Folder(folder) => json!({
            KIND_KEY: FOLDER,
            ID_KEY: folder.id,
            NAME_KEY: folder.name,
            SPACE_ID_KEY: folder.space_id,
            SPACE_NAME_KEY: folder.space_name,
        }),
        Favorite::List(favorite) => json!({
            KIND_KEY: LIST,
            ID_KEY: favorite.list.id,
            NAME_KEY: favorite.list.name,
            COLOR_KEY: favorite.list.color,
            SPACE_ID_KEY: favorite.space_id,
            SPACE_NAME_KEY: favorite.space_name,
            FOLDER_NAME_KEY: favorite.folder_name,
        }),
    }
}

/// The Favorite `value` holds; none unless it has a kind, an identifier and a Space.
fn decode_favorite(value: &Value) -> Option<Favorite> {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let id = text(ID_KEY)?;
    let space_id = text(SPACE_ID_KEY)?;
    let name = text(NAME_KEY).unwrap_or_default();
    let space_name = text(SPACE_NAME_KEY).unwrap_or_default();
    match value.get(KIND_KEY).and_then(Value::as_str)? {
        FOLDER => Some(Favorite::Folder(FavoriteFolder {
            id,
            name,
            space_id,
            space_name,
        })),
        LIST => Some(Favorite::List(FavoriteList {
            list: List {
                id,
                name,
                color: text(COLOR_KEY),
            },
            space_id,
            space_name,
            folder_name: text(FOLDER_NAME_KEY),
        })),
        // A kind written by a later version that this one does not know.
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use clickup::List;

    use super::*;
    use crate::favorites::favorite::fixtures::{folder, list};

    fn ids(items: &FavoriteItems, workspace_id: &str) -> Vec<String> {
        items
            .of_workspace(workspace_id)
            .iter()
            .map(|favorite| favorite.id().to_owned())
            .collect()
    }

    #[test]
    fn the_file_is_beside_the_preferences() {
        let file = favorites_file(|name| (name == "XDG_CONFIG_HOME").then(|| "/config".to_owned()));

        assert_eq!(
            file,
            Some(PathBuf::from("/config/better-clickup/favorites.json"))
        );
    }

    #[test]
    fn the_favorites_kept_read_back_as_they_were() {
        let mut items = FavoriteItems::default();
        items.add("333", folder("JA_ELAMAP"));
        items.add(
            "333",
            Favorite::List(FavoriteList {
                list: List {
                    id: "901".to_owned(),
                    name: "QA".to_owned(),
                    color: Some("#e50000".to_owned()),
                },
                space_id: "Clients".to_owned(),
                space_name: "Clients".to_owned(),
                folder_name: Some("JA_ELAMAP".to_owned()),
            }),
        );
        items.add("444", list("Sprint 14"));

        assert_eq!(decode(&encode(&items)), items);
    }

    #[test]
    fn content_that_does_not_read_holds_no_favorite() {
        assert_eq!(decode(b"not json"), FavoriteItems::default());
    }

    #[test]
    fn a_favorite_that_does_not_read_is_left_out() {
        let content = br#"{ "workspaces": { "333": [
            { "kind": "folder", "name": "No id", "space_id": "Product" },
            { "kind": "space", "id": "Product", "space_id": "Product" },
            { "kind": "folder", "id": "JA_ELAMAP", "name": "JA_ELAMAP", "space_id": "Product" }
        ] } }"#;

        assert_eq!(ids(&decode(content), "333"), ["JA_ELAMAP"]);
    }

    #[test]
    fn a_missing_file_holds_no_favorite() {
        let items = read_favorites(Path::new("/nonexistent/better-clickup/favorites.json"));

        assert_eq!(items, FavoriteItems::default());
    }
}
