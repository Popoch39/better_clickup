//! The Gateway end to end: started in process with its own store, pointed at a simulated
//! ClickUp, and driven through the public client of the ClickUp crate. One module per area.

mod authorized_user;
mod board;
mod comments;
mod common;
mod credential_storage;
mod failures;
mod hierarchy;
mod rate_limit;
mod refusal;
mod sign_in;
