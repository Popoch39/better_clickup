//! The columns of the List view of the List of the board, as the user set them in ClickUp: read
//! once, as the List view first shows the board.

use std::sync::Arc;

use clickup::{Error, ListColumns};
use gpui_kit::{Context, Task};

use super::Board;
use crate::services::RuntimeBridge;

/// How far the columns of the List view are read.
#[derive(Default)]
pub(in crate::features::board::state) enum ColumnsRead {
    #[default]
    Unread,
    /// Being read; dropping the read cancels it.
    Reading { _read: Task<()> },
    /// Read: none when the List has no List view that sets columns, or their read failed.
    Read(Option<ListColumns>),
}

impl Board {
    /// Reads the columns of the List view of the List, unless they are read or being read.
    pub fn load_list_columns(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.columns, ColumnsRead::Unread) {
            return;
        }
        let client = Arc::clone(&self.client);
        let list_id = self.list.id.clone();
        self.columns = ColumnsRead::Reading {
            _read: RuntimeBridge::load(
                async move { client.list_columns(&list_id).await },
                Self::finish_list_columns,
                cx,
            ),
        };
    }

    pub(in crate::features::board::state) fn finish_list_columns(
        &mut self,
        result: Result<Option<ListColumns>, Error>,
        cx: &mut Context<Self>,
    ) {
        let columns = result.unwrap_or_else(|error| {
            // The List view falls back on its own columns: nothing to tell beyond a refusal.
            Self::take_in_failure(&error, cx);
            None
        });
        self.columns = ColumnsRead::Read(columns);
        cx.notify();
    }

    /// The columns of the List view, as the user set them in ClickUp; none until they are read,
    /// or when ClickUp has none.
    pub fn list_columns(&self) -> Option<&ListColumns> {
        match &self.columns {
            ColumnsRead::Read(columns) => columns.as_ref(),
            ColumnsRead::Unread | ColumnsRead::Reading { .. } => None,
        }
    }
}
