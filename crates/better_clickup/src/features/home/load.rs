//! Where the load of Home stands, which each of its cards shows.

use std::rc::Rc;

use gpui_kit::SharedString;

use super::buckets::Buckets;

/// Where the load of the Tasks of Home stands.
#[derive(Clone)]
pub enum HomeLoad {
    /// The first load of the Workspace shown is under way: the cards keep their place.
    Loading,
    /// The Tasks, sorted into their buckets.
    Loaded(Rc<Buckets>),
    /// The load failed, for this reason.
    Failed(SharedString),
}
