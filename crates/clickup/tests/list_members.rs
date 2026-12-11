//! Listing who the Tasks of a List can be assigned to, driven through the public client against
//! a simulated ClickUp.

mod common;

use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{AUTHORIZATION, client_for};

#[tokio::test]
async fn lists_the_members_of_the_list_in_the_order_clickup_gives_them() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/list/900/member"))
        .and(header("Authorization", AUTHORIZATION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "members": [
                {"id": 812, "username": "Ada Lovelace", "email": "ada@example.com",
                 "color": "#7b68ee", "initials": "AL", "profilePicture": null},
                {"id": 813, "username": "Alan Turing", "email": "alan@example.com",
                 "color": null, "initials": "AT", "profilePicture": "https://example.com/a.png"},
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let members = client_for(&server)
        .list_members("900")
        .await
        .expect("the members are listed");

    let names: Vec<(&str, &str)> = members
        .iter()
        .map(|user| (user.id.as_str(), user.username.as_str()))
        .collect();
    assert_eq!(names, [("812", "Ada Lovelace"), ("813", "Alan Turing")]);
    assert_eq!(
        members[1].avatar_url.as_deref(),
        Some("https://example.com/a.png")
    );
}
