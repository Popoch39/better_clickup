//! The screens of the app, one folder each.

mod board;
mod shell;
mod sign_in;

pub use board::bind_board_keys;
pub use shell::ShellView;
pub use sign_in::SignInView;
