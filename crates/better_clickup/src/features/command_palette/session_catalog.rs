//! What the Command palette searches, gathered from what the Session has in memory.

use super::search::Catalog;
use crate::favorites::{Favorites, shown_favorites};
use crate::session::{Overview, Session, SessionState, SpaceContentState};

/// What the Session has in memory to search: its Workspaces, the Spaces of the Workspace shown,
/// the Folders and Lists of those whose content is loaded, the `favorites` of that Workspace and
/// what was opened most recently in it. The Tasks come from the Task index.
pub fn session_catalog(session: &Session, favorites: &Favorites) -> Catalog {
    let SessionState::SignedIn {
        overview: Overview::Loaded(workspaces),
        ..
    } = session.state()
    else {
        return Catalog::default();
    };
    let shown = session.shown_workspace();
    let mut catalog = Catalog::new(workspaces, shown, |space_id| {
        match session.space_content(space_id)? {
            SpaceContentState::Loaded(content) => Some(content),
            SpaceContentState::Loading | SpaceContentState::Failed(_) => None,
        }
    });
    catalog.set_favorites(&shown_favorites(favorites, session));
    if let Some(shown) = shown {
        let recent_items = session.recent_items();
        let workspace_id = &shown.workspace.id;
        catalog.set_recent(
            recent_items.tasks(workspace_id),
            recent_items.lists(workspace_id),
        );
    }
    catalog
}
