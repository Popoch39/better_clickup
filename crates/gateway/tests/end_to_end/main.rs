//! The Gateway end to end: started in process with its own store, pointed at a simulated
//! ClickUp, and driven through the public client of the ClickUp crate. One module per area.

mod authorized_user;
mod board;
mod change_notices;
mod comments;
mod common;
mod credential_storage;
mod failures;
mod hierarchy;
mod oauth;
mod push_helpers;
mod rate_limit;
mod refusal;
mod session_lifetime;
mod sign_in;
mod sign_out;
mod webhook_deliveries;
mod webhook_lifecycle;
mod workspace_tasks;
