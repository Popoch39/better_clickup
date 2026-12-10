//! What every test file needs to drive the public client against a simulated ClickUp.

use clickup::Client;
use wiremock::MockServer;

pub const ACCESS_TOKEN: &str = "81234_TESTACCESSTOKEN";
/// The `Authorization` value a client built with [`ACCESS_TOKEN`] sends.
pub const AUTHORIZATION: &str = "Bearer 81234_TESTACCESSTOKEN";

pub fn client_for(server: &MockServer) -> Client {
    Client::with_access_token(ACCESS_TOKEN, Some(&server.uri())).expect("the client builds")
}
