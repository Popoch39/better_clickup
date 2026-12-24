//! The screens of the app, one folder each.

mod board;
mod command_palette;
mod folder;
mod home;
mod inbox;
mod preferences;
mod shell;
mod sign_in;
mod toasts;

pub use board::{
    bind_assignee_menu_keys, bind_board_keys, bind_comment_composer_keys, bind_date_picker_keys,
    bind_field_menu_keys, bind_filter_menu_keys, bind_image_viewer_keys, bind_new_task_sheet_keys,
    bind_priority_menu_keys, bind_status_menu_keys, bind_tag_menu_keys, bind_task_sheet_keys,
    bind_task_text_editor_keys,
};
pub use command_palette::bind_command_palette_keys;
pub use inbox::InboxPage;
pub use preferences::PreferencesView;
pub use shell::ShellView;
pub use sign_in::SignInView;
pub use toasts::{bind_toast_keys, send_waiting_before_closing, send_waiting_before_quitting};
