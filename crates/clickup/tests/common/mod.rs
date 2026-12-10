//! What every test file needs to drive the public client against a simulated ClickUp.

use clickup::Client;
use wiremock::MockServer;

pub const CREDENTIAL: &str = "pk_81234_TESTCREDENTIAL";

pub fn client_for(server: &MockServer) -> Client {
    Client::new(CREDENTIAL, Some(&server.uri())).expect("the client builds")
}
