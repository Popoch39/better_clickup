//! Payloads of the Gateway's stream of Change notices.

use serde::Deserialize;

use crate::model::{ChangeKind, ChangeNotice};

/// The data of one event of the stream.
#[derive(Deserialize)]
pub(crate) struct WireChangeNotice {
    kind: WireChangeKind,
    task_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireChangeKind {
    TaskCreated,
    TaskChanged,
    TaskDeleted,
    TaskMoved,
    CommentPosted,
    CommentChanged,
}

impl From<WireChangeNotice> for ChangeNotice {
    fn from(notice: WireChangeNotice) -> Self {
        let kind = match notice.kind {
            WireChangeKind::TaskCreated => ChangeKind::TaskCreated,
            WireChangeKind::TaskChanged => ChangeKind::TaskChanged,
            WireChangeKind::TaskDeleted => ChangeKind::TaskDeleted,
            WireChangeKind::TaskMoved => ChangeKind::TaskMoved,
            WireChangeKind::CommentPosted => ChangeKind::CommentPosted,
            WireChangeKind::CommentChanged => ChangeKind::CommentChanged,
        };
        Self {
            kind,
            task_id: notice.task_id,
        }
    }
}
