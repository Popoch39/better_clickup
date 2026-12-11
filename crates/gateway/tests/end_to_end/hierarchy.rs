//! The Workspaces, their Spaces and the Folders and Lists of a Space, read through the Gateway.

use clickup::{Folder, List, Space, SpaceContent, Workspace};
use serde_json::json;
use wiremock::MockServer;
use wiremock::matchers::query_param;

use crate::common::{clickup_request, client_for, ok, signed_in_gateway};

#[tokio::test]
async fn reads_the_workspaces_clickup_answers_with() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/team")
        .respond_with(ok(json!({"teams": [{"id": "9001", "name": "Acme"}]})))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let workspaces = client_for(&gateway, &session_token).workspaces().await;

    let acme = Workspace {
        id: "9001".to_owned(),
        name: "Acme".to_owned(),
        color: None,
        avatar_url: None,
    };
    assert_eq!(workspaces.ok(), Some(vec![acme]));
}

#[tokio::test]
async fn reads_the_non_archived_spaces_of_a_workspace() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/team/9001/space")
        .and(query_param("archived", "false"))
        .respond_with(ok(
            json!({"spaces": [{"id": "790", "name": "Support", "private": true}]}),
        ))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let spaces = client_for(&gateway, &session_token).spaces("9001").await;

    let support = Space {
        id: "790".to_owned(),
        name: "Support".to_owned(),
        private: true,
        color: None,
        avatar_url: None,
    };
    assert_eq!(spaces.ok(), Some(vec![support]));
}

#[tokio::test]
async fn reads_the_folders_and_the_folderless_lists_of_a_space() {
    let clickup = MockServer::start().await;
    clickup_request("GET", "/v2/space/790/folder")
        .and(query_param("archived", "false"))
        .respond_with(ok(json!({"folders": [
            {"id": "457", "name": "Roadmap", "hidden": false, "lists": [{"id": "124", "name": "Q1"}]},
        ]})))
        .mount(&clickup)
        .await;
    clickup_request("GET", "/v2/space/790/list")
        .and(query_param("archived", "false"))
        .respond_with(ok(json!({"lists": [{"id": "127", "name": "Inbox"}]})))
        .mount(&clickup)
        .await;
    let (gateway, session_token) = signed_in_gateway(&clickup).await;

    let content = client_for(&gateway, &session_token)
        .space_content("790")
        .await;

    let expected = SpaceContent {
        folders: vec![Folder {
            id: "457".to_owned(),
            name: "Roadmap".to_owned(),
            lists: vec![list("124", "Q1")],
        }],
        folderless_lists: vec![list("127", "Inbox")],
    };
    assert_eq!(content.ok(), Some(expected));
}

fn list(id: &str, name: &str) -> List {
    List {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}
