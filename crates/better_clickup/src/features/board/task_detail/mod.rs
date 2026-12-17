//! What the drawer and the sheet of a Task both show: the Task they keep as they leave, its name
//! and description, which edit in place, the chips
//! that change its Status, priority, dates and assignees, its Attachments, Subtasks and Checklists, and its Comments
//! with the composer to add one.

mod assignee_menu;
mod assignee_picker;
mod attachments;
mod checklist_filter;
mod checklist_list;
mod comment_composer;
mod comment_images;
mod comment_row;
mod comments;
mod date_picker;
mod description_images;
mod edit_target;
mod popover_surface;
mod priority_menu;
mod priority_picker;
mod property_chip;
mod shown;
mod status_picker;
mod subtask_list;
mod text_editor;

#[cfg(test)]
pub use assignee_menu::PEOPLE_SELECTOR as ASSIGNEE_MENU_SELECTOR;
pub use assignee_menu::{AssigneeMenu, AssigneeTrigger, bind_assignee_menu_keys};
pub use assignee_picker::AssigneePicker;
pub use attachments::TaskAttachments;
#[cfg(test)]
pub use attachments::{ATTACHMENTS_SELECTOR, TILE_SELECTOR as ATTACHMENT_TILE_SELECTOR};
pub use checklist_filter::ChecklistFilter;
pub use checklist_list::ChecklistList;
pub use comment_composer::CommentComposer;
pub use comments::{CommentsSection, comment_list};
pub use date_picker::{DatesPicker, bind_date_picker_keys};
pub use description_images::DescriptionImages;
pub use edit_target::EditTarget;
pub use priority_menu::{PriorityMenu, PriorityTrigger, TriggerLook, bind_priority_menu_keys};
pub use priority_picker::PriorityPicker;
pub use shown::{Shown, remember_shown};
pub use status_picker::StatusPicker;
pub use subtask_list::SubtaskList;
#[cfg(test)]
pub use text_editor::{DESCRIPTION_IMAGES_SELECTOR, DESCRIPTION_SELECTOR, TITLE_SELECTOR};
pub use text_editor::{
    EditableDescription, EditableTitle, TaskText, TaskTextEditor, TextLook,
    bind_task_text_editor_keys,
};
