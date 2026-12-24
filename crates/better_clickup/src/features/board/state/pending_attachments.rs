//! The files being attached to the Tasks of a board, kept until ClickUp answers for each.

use std::path::PathBuf;
use std::sync::Arc;

use clickup::{Attachment, Client, Error, NewAttachment};
use gpui_kit::SharedString;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;

/// How many files are read and sent at once.
const SENDS_AT_ONCE: usize = 3;

/// A file the user gives to attach to a Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileToAttach {
    /// A file of this computer, picked, dropped or copied. It is read only as it is sent.
    OnDisk(PathBuf),
    /// Content that is in no file, such as a screenshot pasted.
    InMemory(NewAttachment),
}

/// Why a file was not attached.
#[derive(Debug)]
pub enum AttachFailure {
    /// The file could not be read from this computer.
    Unreadable(std::io::Error),
    /// ClickUp did not take the file.
    Refused(Error),
}

impl FileToAttach {
    /// The name the file is attached under.
    pub fn name(&self) -> String {
        match self {
            Self::OnDisk(path) => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            Self::InMemory(file) => file.name.clone(),
        }
    }

    async fn read(self) -> std::io::Result<NewAttachment> {
        let name = self.name();
        match self {
            Self::OnDisk(path) => {
                let content = spawn_blocking(move || std::fs::read(path))
                    .await
                    .map_err(std::io::Error::other)??;
                Ok(NewAttachment { name, content })
            }
            Self::InMemory(file) => Ok(file),
        }
    }

    /// Attaches the file to the Task `task_id`, once `limit` leaves it room.
    pub(super) async fn send(
        self,
        task_id: &str,
        client: &Client,
        limit: &Semaphore,
    ) -> Result<Attachment, AttachFailure> {
        // Never closed: the permit is always granted. Taken before the read, so that only the
        // files being sent are held in memory.
        let _permit = limit.acquire().await;
        let file = self.read().await.map_err(AttachFailure::Unreadable)?;
        client
            .attach_file(task_id, file)
            .await
            .map_err(AttachFailure::Refused)
    }
}

/// A file on its way to ClickUp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAttachment {
    /// Tells the file apart from the others of the board, whatever their names.
    pub number: u64,
    pub name: SharedString,
    task_id: String,
}

pub struct PendingAttachments {
    /// In the order they were given.
    pending: Vec<PendingAttachment>,
    count: u64,
    limit: Arc<Semaphore>,
}

impl Default for PendingAttachments {
    fn default() -> Self {
        Self {
            pending: Vec::new(),
            count: 0,
            limit: Arc::new(Semaphore::new(SENDS_AT_ONCE)),
        }
    }
}

impl PendingAttachments {
    /// The files being attached to the Task `task_id`, in the order they were given.
    pub fn of(&self, task_id: &str) -> impl Iterator<Item = &PendingAttachment> {
        self.pending
            .iter()
            .filter(move |pending| pending.task_id == task_id)
    }

    /// Adds the file `name`, being attached to the Task `task_id`, and returns its number.
    pub(super) fn add(&mut self, task_id: &str, name: String) -> u64 {
        self.count += 1;
        self.pending.push(PendingAttachment {
            number: self.count,
            name: name.into(),
            task_id: task_id.to_owned(),
        });
        self.count
    }

    /// Takes the file `number` off, once it is attached or refused.
    pub(super) fn finish(&mut self, number: u64) {
        self.pending.retain(|pending| pending.number != number);
    }

    /// What keeps the files sent at once to a few.
    pub(super) fn limit(&self) -> Arc<Semaphore> {
        Arc::clone(&self.limit)
    }
}
