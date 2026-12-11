//! Signing out of the Gateway.

use reqwest::header::AUTHORIZATION;

use super::{Client, read_success};
use crate::error::Error;

/// The route of the Gateway that ends the Session of the Session Token it carries.
const SIGN_OUT_PATH: &str = "/sign-out";

impl Client {
    /// Ends the Session of a client built with [`Client::with_session_token`]: the Session Token
    /// stops working at once, and the Gateway deletes the ClickUp credential it held.
    ///
    /// # Errors
    ///
    /// Any [`Error`]. [`Error::Unauthorized`] when the Gateway knows no such Session.
    pub async fn sign_out(&self) -> Result<(), Error> {
        let response = self
            .http
            .post(format!("{}{SIGN_OUT_PATH}", self.base_url))
            .header(AUTHORIZATION, self.authorization.clone())
            .send()
            .await
            .map_err(Error::Transport)?;
        read_success(response).await
    }
}
