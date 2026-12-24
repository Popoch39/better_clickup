//! What the drawer and the sheet of a Task both show: the Task they keep as they leave, its name
//! and description, which edit in place, the chips that change its Status, priority, dates,
//! assignees, time estimate, Sprint points and tags, its time tracked and its Custom Fields, read
//! only, its Attachments, Subtasks and Checklists, and its activity, Comments among what happened
//! to it, with the composer to add one.

mod activity;
mod assignee_menu;
mod assignee_picker;
mod attachments;
mod checklist_filter;
mod checklist_list;
mod comment_assignment;
mod comment_composer;
mod comment_images;
mod comment_in_view;
mod comment_row;
mod comment_thread;
mod date_picker;
mod description_images;
mod edit_target;
mod field_menu;
mod field_picker;
mod field_value;
mod mention_picker;
pub mod popover_surface;
mod priority_menu;
mod priority_picker;
mod property_chip;
mod quantity_menu;
mod quantity_picker;
mod shown;
mod status_menu;
mod status_picker;
mod subtask_list;
mod tag_menu;
mod tag_picker;
mod text_editor;
mod time_spent;

#[cfg(test)]
pub use activity::EVENT_SELECTOR as ACTIVITY_EVENT_SELECTOR;
pub use activity::{ActivitySection, activity_list};
#[cfg(test)]
pub use assignee_menu::PEOPLE_SELECTOR as ASSIGNEE_MENU_SELECTOR;
pub use assignee_menu::{AssigneeMenu, AssigneeTrigger, bind_assignee_menu_keys};
pub use assignee_picker::AssigneePicker;
#[cfg(test)]
pub use assignee_picker::CHIP_SELECTOR as ASSIGNEE_CHIP_SELECTOR;
#[cfg(test)]
pub use attachments::{
    ATTACHMENTS_SELECTOR, DROP_VEIL_SELECTOR, PENDING_TILE_SELECTOR,
    TILE_SELECTOR as ATTACHMENT_TILE_SELECTOR,
};
pub use attachments::{AttachmentDropZone, TaskAttachments, paste_attachments, paste_binding};
pub use checklist_filter::ChecklistFilter;
pub use checklist_list::ChecklistList;
#[cfg(test)]
pub use comment_composer::ATTACH_SELECTOR as COMPOSER_ATTACH_SELECTOR;
pub use comment_composer::{CommentComposer, bind_comment_composer_keys};
pub use comment_in_view::{CommentAnchor, CommentInView};
pub use date_picker::{DatesMenu, DatesPicker, bind_date_picker_keys};
pub use description_images::DescriptionImages;
pub use edit_target::EditTarget;
pub use field_menu::{FieldEditor, bind_field_menu_keys};
pub use field_picker::FieldPicker;
pub use field_value::{choice_badge, custom_field_value, field_value};
pub use priority_menu::{PriorityMenu, PriorityTrigger, bind_priority_menu_keys};
pub use priority_picker::PriorityPicker;
pub use quantity_menu::Quantity;
pub use quantity_picker::QuantityPicker;
pub use shown::{Shown, remember_shown};
pub use status_menu::{StatusMenu, bind_status_menu_keys};
pub use status_picker::StatusPicker;
pub use subtask_list::SubtaskList;
pub use tag_menu::{TagMenu, bind_tag_menu_keys};
pub use tag_picker::TagPicker;
pub use text_editor::{
    CommentEditor, EditableDescription, EditableTitle, TaskText, TaskTextEditor, TextLook,
    bind_task_text_editor_keys,
};
#[cfg(test)]
pub use text_editor::{DESCRIPTION_IMAGES_SELECTOR, DESCRIPTION_SELECTOR, TITLE_SELECTOR};
pub use time_spent::{remaining_value, tracked_value};
