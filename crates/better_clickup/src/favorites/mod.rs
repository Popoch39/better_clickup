//! The Favorites: the Folders and the Lists the user marked in a Workspace to find them again
//! quickly, in the sidebar and first in the Command palette. They are kept in a file across
//! launches, on this computer, and outlive every Session.
//!
//! `favorite` is what one of them is and how it stands in the Workspace now, `items` the
//! Favorites of every Workspace, `file` how they are kept, all without gpui; `entity` is the one
//! entity views read and change them through, and `shown` the Favorites of the Workspace shown.

mod entity;
mod favorite;
mod file;
mod items;
mod shown;

pub use entity::Favorites;
pub use favorite::{Favorite, FavoriteFolder, FavoriteList};
pub use shown::shown_favorites;
