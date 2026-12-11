//! The Folder page: the header of the Folder, with what needs attention across its Lists, over
//! its Lists as tiles. A view of its own, cached by the shell; each tile is a view of its own too,
//! so a tile easing under the pointer draws that tile again and nothing else.
//!
//! The boards of the Lists load as the page opens, a few at a time, and each tile fills in as its
//! own arrives.

use std::rc::Rc;
use std::sync::Arc;

use clickup::{Client, Error};
use gpui_kit::component::v_flex;
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Task,
    WeakEntity, Window, div, px,
};
use tokio::sync::Semaphore;

use super::digest::ListDigest;
use super::folder_summary::FolderSummary;
use super::header::FolderHeader;
use super::list_load::ListLoad;
use super::lists_section::lists_section;
use super::tile::ListTile;
use crate::features::board::today;
use crate::format::board_failure_message;
use crate::services::RuntimeBridge;
use crate::session::{SelectedFolder, SelectedList, Session, ends_session};
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};

/// How many boards load at once: a Folder of many Lists does not spend the rate limit of
/// ClickUp in one burst, and the first tiles fill in first.
const MAX_CONCURRENT_LOADS: usize = 3;
/// The narrowest a column of tiles gets before the grid drops one.
const MIN_COLUMN_WIDTH: f32 = 260.;
/// The most columns of tiles, as the design lays them out.
const MAX_COLUMNS: u16 = 3;

pub struct FolderPage {
    selected: SelectedFolder,
    session: WeakEntity<Session>,
    /// One per List of the Folder, in its order.
    tiles: Vec<Entity<ListTile>>,
    /// Where the board of each List stands, in the same order.
    loads: Vec<ListLoad>,
    /// What the header says across the Lists, once every board has loaded or failed.
    summary: Option<Rc<FolderSummary>>,
    /// The loads in flight. Dropping the page cancels them.
    _loads: Vec<Task<()>>,
}

impl FolderPage {
    pub fn new(
        selected: SelectedFolder,
        client: Arc<Client>,
        session: &Entity<Session>,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = session.downgrade();
        let tiles = Self::tiles(&selected, &session, cx);
        let limit = Arc::new(Semaphore::new(MAX_CONCURRENT_LOADS));
        let loads = selected
            .folder
            .lists
            .iter()
            .enumerate()
            .map(|(place, list)| {
                Self::load(
                    place,
                    list.id.clone(),
                    Arc::clone(&client),
                    Arc::clone(&limit),
                    cx,
                )
            })
            .collect();
        Self {
            loads: vec![ListLoad::Loading; selected.folder.lists.len()],
            selected,
            session,
            tiles,
            summary: None,
            _loads: loads,
        }
    }

    pub fn folder_id(&self) -> &str {
        &self.selected.folder.id
    }

    /// Where the page lies in the main area: all of it. A cached view is laid out from this
    /// style, not from its content.
    pub fn layout() -> StyleRefinement {
        StyleRefinement::default().size_full()
    }

    fn tiles(
        selected: &SelectedFolder,
        session: &WeakEntity<Session>,
        cx: &mut Context<Self>,
    ) -> Vec<Entity<ListTile>> {
        let folder = &selected.folder;
        folder
            .lists
            .iter()
            .enumerate()
            .map(|(place, list)| {
                let opening = SelectedList {
                    list: list.clone(),
                    space_name: selected.space_name.clone(),
                    folder_name: Some(folder.name.clone()),
                };
                let session = session.clone();
                cx.new(|_| ListTile::new(opening, place, session))
            })
            .collect()
    }

    /// Loads the board of the List `list_id`, at `place` in the Folder, and works out its digest
    /// off the UI thread.
    fn load(
        place: usize,
        list_id: String,
        client: Arc<Client>,
        limit: Arc<Semaphore>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let work = async move {
            // The semaphore is never closed: a permit always comes.
            let _permit = limit.acquire_owned().await.ok();
            let content = client.board_content(&list_id).await?;
            Ok::<_, Error>(ListDigest::of(&content, today()))
        };
        RuntimeBridge::load(
            work,
            move |page: &mut Self, result, cx| page.finish_load(place, result, cx),
            cx,
        )
    }

    fn finish_load(
        &mut self,
        place: usize,
        result: Result<ListDigest, Error>,
        cx: &mut Context<Self>,
    ) {
        let load = match result {
            Ok(digest) => ListLoad::Loaded(Rc::new(digest)),
            Err(error) => {
                self.take_in_failure(&error, cx);
                ListLoad::Failed(board_failure_message(&error))
            }
        };
        if let Some(tile) = self.tiles.get(place) {
            let load = load.clone();
            tile.update(cx, |tile, cx| tile.set_load(load, cx));
        }
        if let Some(slot) = self.loads.get_mut(place) {
            *slot = load;
        }
        self.summarize();
        cx.notify();
    }

    /// Ends the Session the Gateway refused a board for.
    fn take_in_failure(&self, error: &Error, cx: &mut Context<Self>) {
        if ends_session(error) {
            // A Session already released has nothing left to end.
            self.session
                .update(cx, |session, cx| session.end_refused(cx))
                .ok();
        }
    }

    /// Works out what the header says once every board has loaded or failed, from those that
    /// loaded.
    fn summarize(&mut self) {
        if !self.loads.iter().all(ListLoad::is_settled) {
            return;
        }
        let lists: Vec<(&str, &ListDigest)> = self
            .selected
            .folder
            .lists
            .iter()
            .zip(&self.loads)
            .filter_map(|(list, load)| match load {
                ListLoad::Loaded(digest) => Some((list.name.as_str(), digest.as_ref())),
                ListLoad::Loading | ListLoad::Failed(_) => None,
            })
            .collect();
        self.summary = Some(Rc::new(FolderSummary::of(&lists)));
    }
}

/// How many columns of tiles fit the main area of a window `window_width` wide.
fn grid_columns(window_width: Pixels) -> u16 {
    let main_width = f32::from(window_width) - RAIL_WIDTH - SIDEBAR_WIDTH - SHELL_GAP * 2.;
    let fitting = ((main_width + SHELL_GAP) / (MIN_COLUMN_WIDTH + SHELL_GAP)).floor();
    (fitting as u16).clamp(1, MAX_COLUMNS)
}

impl Render for FolderPage {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let columns = grid_columns(window.viewport_size().width);
        div()
            .id("folder-page")
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .gap(px(SHELL_GAP))
                    .child(FolderHeader::new(&self.selected, self.summary.clone()))
                    .child(lists_section(&self.tiles, columns)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_window_lays_the_tiles_out_in_three_columns() {
        assert_eq!(grid_columns(px(1440.)), 3);
    }

    #[test]
    fn a_narrower_window_drops_a_column() {
        assert_eq!(grid_columns(px(1000.)), 2);
    }

    #[test]
    fn a_narrow_window_keeps_one_column() {
        assert_eq!(grid_columns(px(500.)), 1);
    }
}
