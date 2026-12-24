//! The Board view of the open List.

mod board_columns;
mod bulk_bar;
mod card;
mod card_actions;
mod card_context;
mod card_cover;
mod card_field;
mod card_footer;
mod card_menu;
mod card_subtasks;
mod change_request;
mod column;
mod column_view;
mod columns;
mod dock;
mod done_toggle;
mod drag;
#[cfg(test)]
mod draw_count;
mod drawer;
mod due_date;
mod empty_field_trigger;
mod failure;
mod field_edit;
mod filter;
mod filter_empty;
mod filter_menu;
mod filter_motion;
mod filter_search;
mod filter_toolbar;
#[cfg(test)]
pub(crate) mod fixtures;
mod image_viewer;
mod list_header;
mod list_summary;
mod list_view;
mod new_task_field;
mod new_task_sheet;
mod refresh;
mod remote_change;
mod sheet;
mod skeleton;
mod state;
mod task_count;
mod task_create;
mod task_detail;
mod task_draft;
mod task_edit;
mod task_move;
mod task_parts;
mod updated_label;
mod view;

pub(crate) use change_request::send_change;
pub(crate) use dock::DOCK_REACH;
pub(crate) use due_date::{DueDate, DueTone, due_tone, late_label, local_date, today};
pub use filter_menu::bind_filter_menu_keys;
pub use image_viewer::{ImageViewer, bind_image_viewer_keys};
pub use new_task_sheet::{NewTaskSheet, bind_new_task_sheet_keys};
pub(crate) use refresh::{Now, STALE_AFTER};
pub use sheet::{TaskSheet, bind_task_sheet_keys};
pub(crate) use state::{AttachFailure, Board, Freshness, Notice, Removal};
pub use state::{CommentAt, TaskGone, TaskOpened};
pub use task_detail::{
    bind_assignee_menu_keys, bind_comment_composer_keys, bind_date_picker_keys,
    bind_field_menu_keys, bind_priority_menu_keys, bind_status_menu_keys, bind_tag_menu_keys,
    bind_task_text_editor_keys,
};
pub(crate) use task_edit::TaskChange;
pub(crate) use task_parts::{priority_label, priority_mark};
pub(crate) use updated_label::freshness_label;
pub use view::{BoardView, bind_board_keys};
