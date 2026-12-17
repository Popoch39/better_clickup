//! The sheet that opens over the window with the whole of the selected Task, in place of the
//! drawer when the Preferences say so.

mod choreography;
mod custom_fields;
mod fit;
mod property_grid;
mod scrolls;
mod sections;
mod top_bar;
mod view;

pub(super) use choreography::{SheetFrame, sheet_frame};
pub(super) use fit::{WINDOW_MARGIN, top};
pub use view::{TaskSheet, bind_task_sheet_keys};
