//! The Gateway end to end: started in process with its own store, pointed at a simulated
//! ClickUp, and driven through the public client of the ClickUp crate. One module per area.

mod authorized_user;
mod change_notices;
mod common;
mod credential_storage;
mod push_helpers;
mod sign_in;
mod webhook_deliveries;
