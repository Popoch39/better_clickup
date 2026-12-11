//! The Gateway end to end: started in process with its own store, pointed at a simulated
//! ClickUp, and driven through the public client of the ClickUp crate. One module per area.

mod authorized_user;
mod common;
mod credential_storage;
mod session_lifetime;
mod sign_in;
mod sign_out;
