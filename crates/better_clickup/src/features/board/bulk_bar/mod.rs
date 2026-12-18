//! The bulk bar: once Tasks are checked in the List view, it takes the place of the dock at the
//! bottom of the view, says how many are checked, and changes them all at once: their Status,
//! assignees, dates, priority and tags, or deletes them. Each change goes to ClickUp Task by Task,
//! as ClickUp has no request that changes several.

mod actions;
mod bar;

#[cfg(test)]
pub use actions::BULK_DELETE_SELECTOR;
#[cfg(test)]
pub use bar::BULK_BAR_SELECTOR;
pub use bar::BulkBar;
