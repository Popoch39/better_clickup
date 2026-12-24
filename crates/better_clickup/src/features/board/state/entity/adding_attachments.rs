//! How the Board attaches files to its Tasks: each shows at once as pending while it is read and
//! sent, then as the Attachment ClickUp made of it, or leaves with a notice.

use std::iter::once;
use std::path::PathBuf;
use std::sync::Arc;

use clickup::Attachment;
use gpui_kit::{Context, PathPromptOptions};

use super::super::pending_attachments::{AttachFailure, FileToAttach, PendingAttachments};
use super::Board;
use crate::features::board::state::Notice;
use crate::services::{AttachmentCache, RuntimeBridge};

impl Board {
    /// The files being attached to the Tasks of the board.
    pub fn pending_attachments(&self) -> &PendingAttachments {
        &self.pending_attachments
    }

    /// Asks the user for files with the dialog of the system, and attaches those picked to the
    /// Task `task_id`.
    pub fn pick_attachments(&mut self, task_id: &str, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        let task_id = task_id.to_owned();
        cx.spawn(async move |board, cx| {
            // The dialog went away without an answer: nothing was picked.
            let Ok(picked) = picked.await else {
                return;
            };
            board
                .update(cx, |board, cx| match picked {
                    Ok(paths) => board.attach_paths(&task_id, paths.unwrap_or_default(), cx),
                    Err(error) => {
                        eprintln!("Could not open the file dialog: {error:#}");
                        board.show_notice(Notice::FileDialogUnavailable, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    /// Attaches the files at `paths` to the Task `task_id`.
    pub fn attach_paths(
        &mut self,
        task_id: &str,
        paths: impl IntoIterator<Item = PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.attach(task_id, paths.into_iter().map(FileToAttach::OnDisk), cx);
    }

    /// Attaches `files` to the Task `task_id`, a few at a time.
    pub fn attach(
        &mut self,
        task_id: &str,
        files: impl IntoIterator<Item = FileToAttach>,
        cx: &mut Context<Self>,
    ) {
        for file in files {
            self.send_attachment(task_id, file, cx);
        }
        cx.notify();
    }

    fn send_attachment(&mut self, task_id: &str, file: FileToAttach, cx: &mut Context<Self>) {
        let name = file.name();
        let number = self.pending_attachments.add(task_id, name.clone());
        let limit = self.pending_attachments.limit();
        let client = Arc::clone(&self.client);
        let (sent_to, task_id) = (task_id.to_owned(), task_id.to_owned());
        // Detached: a file takes a while to send, and opening another List, which drops this
        // board, must not cut it.
        RuntimeBridge::load(
            async move { file.send(&sent_to, &client, &limit).await },
            move |board: &mut Self, result, cx| {
                board.finish_attachment(number, &task_id, name, result, cx);
            },
            cx,
        )
        .detach();
    }

    /// Shows the Attachment ClickUp made of the file `number`, named `file_name`, or tells why it
    /// was not attached.
    fn finish_attachment(
        &mut self,
        number: u64,
        task_id: &str,
        file_name: String,
        result: Result<Attachment, AttachFailure>,
        cx: &mut Context<Self>,
    ) {
        self.pending_attachments.finish(number);
        match result {
            Ok(attachment) => self.take_in_attachment(task_id, attachment, cx),
            Err(failure) => {
                if let AttachFailure::Refused(error) = &failure {
                    Self::take_in_failure(error, cx);
                }
                self.show_notice(Notice::FileNotAttached { file_name, failure }, cx);
            }
        }
        cx.notify();
    }

    fn take_in_attachment(
        &mut self,
        task_id: &str,
        attachment: Attachment,
        cx: &mut Context<Self>,
    ) {
        if self.attachments.add(task_id, attachment) {
            let known = self.attachments.of(task_id).unwrap_or_default();
            AttachmentCache::remember(task_id, known, cx);
            self.draw_card_again(task_id, cx);
        }
        // A read sent before the file was attached would answer without it: a new one takes its
        // place.
        self.read_attachments_again(once(task_id), cx);
    }
}

#[cfg(test)]
mod tests {
    use clickup::{BoardContent, Error, NewAttachment};
    use gpui_kit::{Entity, TestAppContext};

    use super::*;
    use crate::features::board::fixtures::{status, task};
    use crate::features::board::state::loaded_board;
    use crate::features::toasts::newest_notice;

    fn attachment(id: &str) -> Attachment {
        Attachment {
            id: id.to_owned(),
            name: format!("{id}.png"),
            extension: Some("png".to_owned()),
            url: format!("https://attachments.example/{id}.png"),
            thumbnail_url: None,
        }
    }

    /// A board whose Task `a` has the Attachment `old`, and to which `new.png` is being
    /// attached. Nothing runs the requests: each test answers them itself.
    fn board_attaching(cx: &mut TestAppContext) -> Entity<Board> {
        let board = loaded_board(
            cx,
            BoardContent {
                statuses: vec![status("to do")],
                tasks: vec![task("a", "to do", 0.)],
            },
        );
        cx.update(|cx| {
            RuntimeBridge::silent()
                .expect("the runtime starts")
                .install(cx);
        });
        board.update(cx, |board, cx| {
            board.answer_attachments("a", vec![attachment("old")], cx);
            let file = NewAttachment {
                name: "new.png".to_owned(),
                content: vec![1],
            };
            board.attach("a", [FileToAttach::InMemory(file)], cx);
        });
        board
    }

    fn answer(
        board: &Entity<Board>,
        result: Result<Attachment, AttachFailure>,
        cx: &mut TestAppContext,
    ) {
        board.update(cx, |board, cx| {
            board.finish_attachment(1, "a", "new.png".to_owned(), result, cx);
        });
    }

    /// The names of the files being attached to the Task `task_id`.
    fn pending(board: &Entity<Board>, task_id: &str, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            board
                .pending_attachments()
                .of(task_id)
                .map(|pending| pending.name.to_string())
                .collect()
        })
    }

    /// The ids of the Attachments of the Task `a`.
    fn attached(board: &Entity<Board>, cx: &TestAppContext) -> Vec<String> {
        board.read_with(cx, |board, _| {
            let attachments = board.attachments().of("a").unwrap_or_default();
            attachments.iter().map(|known| known.id.clone()).collect()
        })
    }

    #[test]
    fn a_file_shows_as_pending_on_its_task_only() {
        let mut cx = TestAppContext::single();

        let board = board_attaching(&mut cx);

        assert_eq!(pending(&board, "a", &cx), ["new.png"]);
        assert!(pending(&board, "b", &cx).is_empty());
    }

    #[test]
    fn a_file_clickup_took_joins_the_attachments_of_its_task() {
        let mut cx = TestAppContext::single();
        let board = board_attaching(&mut cx);

        answer(&board, Ok(attachment("new")), &mut cx);

        assert_eq!(attached(&board, &cx), ["old", "new"]);
        assert!(pending(&board, "a", &cx).is_empty());
    }

    #[test]
    fn the_attachments_are_read_again_once_a_file_is_attached() {
        let mut cx = TestAppContext::single();
        let board = board_attaching(&mut cx);

        answer(&board, Ok(attachment("new")), &mut cx);

        assert!(board.read_with(&cx, |board, _| board.attachments().is_pending("a")));
    }

    #[test]
    fn a_file_clickup_refuses_leaves_with_a_notice() {
        let mut cx = TestAppContext::single();
        let board = board_attaching(&mut cx);
        let refusal = AttachFailure::Refused(Error::RateLimited { reset_at: None });

        answer(&board, Err(refusal), &mut cx);

        assert!(pending(&board, "a", &cx).is_empty());
        assert_eq!(attached(&board, &cx), ["old"]);
        let noticed = cx.update(|cx| {
            newest_notice(cx, |notice| {
                matches!(notice, Some(Notice::FileNotAttached { file_name, .. }) if file_name == "new.png")
            })
        });
        assert!(noticed);
    }

    #[test]
    fn the_files_picked_in_the_dialog_are_attached() {
        let mut cx = TestAppContext::single();
        let board = board_attaching(&mut cx);

        board.update(&mut cx, |board, cx| board.pick_attachments("a", cx));
        cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/files/spec.pdf")]));
        cx.run_until_parked();

        assert_eq!(pending(&board, "a", &cx), ["new.png", "spec.pdf"]);
    }
}
