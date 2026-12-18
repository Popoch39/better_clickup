//! How a Task the watch reads is kept in a file of this computer, as JSON: in the Inbox, with
//! each Notification, and in the last watch, with each followed Task.

use clickup::List;
use serde_json::{Value, json};

use super::notification::WatchedTask;
use super::selection::SelectedList;

/// The keys of a Task, and of where the Task sits.
const ID_KEY: &str = "id";
const NAME_KEY: &str = "name";
const LIST_ID_KEY: &str = "list_id";
const LIST_NAME_KEY: &str = "list_name";
const LIST_COLOR_KEY: &str = "list_color";
const SPACE_NAME_KEY: &str = "space_name";
const FOLDER_NAME_KEY: &str = "folder_name";

/// `task`, as a file keeps it.
pub fn encode_watched_task(task: &WatchedTask) -> Value {
    json!({
        ID_KEY: task.id,
        NAME_KEY: task.name,
        LIST_ID_KEY: task.list.list.id,
        LIST_NAME_KEY: task.list.list.name,
        LIST_COLOR_KEY: task.list.list.color,
        SPACE_NAME_KEY: task.list.space_name,
        FOLDER_NAME_KEY: task.list.folder_name,
    })
}

/// The Task `value` holds; none unless it has an identifier and a List.
pub fn decode_watched_task(value: &Value) -> Option<WatchedTask> {
    Some(WatchedTask {
        id: text(value, ID_KEY)?,
        name: text(value, NAME_KEY).unwrap_or_default(),
        list: SelectedList {
            list: List {
                id: text(value, LIST_ID_KEY)?,
                name: text(value, LIST_NAME_KEY).unwrap_or_default(),
                color: text(value, LIST_COLOR_KEY),
            },
            space_name: text(value, SPACE_NAME_KEY).unwrap_or_default(),
            folder_name: text(value, FOLDER_NAME_KEY),
        },
    })
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}
