//! The Favorites of the Workspace the Session shows, as they stand in it now.

use clickup::SpaceContent;

use super::entity::Favorites;
use super::favorite::Favorite;
use crate::session::{Session, SpaceContentState};

/// The Favorites of the Workspace `session` shows, the first marked first: as the loaded
/// content of their Space has them, as they were marked while it loads, and without those that
/// are gone from it. None without a Workspace shown.
pub fn shown_favorites(favorites: &Favorites, session: &Session) -> Vec<Favorite> {
    let Some(shown) = session.shown_workspace() else {
        return Vec::new();
    };
    let spaces = shown.spaces.as_deref().unwrap_or_default();
    let content_of = |space_id: &str| -> Option<&SpaceContent> {
        match session.space_content(space_id)? {
            SpaceContentState::Loaded(content) => Some(content),
            SpaceContentState::Loading | SpaceContentState::Failed(_) => None,
        }
    };
    favorites
        .of_workspace(&shown.workspace.id)
        .iter()
        .filter_map(|favorite| favorite.current(spaces, content_of))
        .collect()
}
