//! The reads of the Attachments of the Tasks of a board. ClickUp lists the Tasks of a List
//! without their Attachments, so each Task is read on its own once its card comes on screen, a
//! few at a time so that a long board does not spend the rate limit of ClickUp.

use std::collections::{HashMap, HashSet, VecDeque};

use clickup::Attachment;
use gpui_kit::Task;

/// How many Tasks are read at once.
const READS_AT_ONCE: usize = 8;

#[derive(Default)]
pub struct AttachmentReads {
    /// The Attachments of the Tasks read so far, by the id of their Task.
    read: HashMap<String, Vec<Attachment>>,
    /// The Tasks whose Attachments are those last known, recalled and not read since: the
    /// addresses of their files may no longer work, as ClickUp signs them for a while only.
    recalled: HashSet<String>,
    /// The Tasks whose Attachments another board read moments ago, and whose card has not
    /// shown yet: it shows them without reading them again.
    known_fresh: HashSet<String>,
    /// The Tasks asked for: waiting, in flight, or answered. A Task whose read failed stays
    /// asked, so that it is not read in a loop.
    asked: HashSet<String>,
    /// The Tasks waiting for their read, the next one first.
    waiting: VecDeque<String>,
    in_flight: HashMap<String, Task<()>>,
    /// Ends the hold of the reads once the rate limit of ClickUp resets.
    hold: Option<Task<()>>,
}

impl AttachmentReads {
    /// The Attachments of the Task `task_id`, once they are read.
    pub fn of(&self, task_id: &str) -> Option<&[Attachment]> {
        self.read.get(task_id).map(Vec::as_slice)
    }

    /// Takes `attachments` as those the Task `task_id` was last known to have, until its read
    /// says otherwise: its card shows them at once, and still asks for the read.
    pub fn recall(&mut self, task_id: &str, attachments: &[Attachment]) {
        if !self.read.contains_key(task_id) {
            self.read.insert(task_id.to_owned(), attachments.to_vec());
            self.recalled.insert(task_id.to_owned());
        }
    }

    /// Takes `attachments` as those the Task `task_id` has, as another board read them moments
    /// ago: its card shows them, and does not read them again until the Task changes.
    pub fn recall_fresh(&mut self, task_id: &str, attachments: &[Attachment]) {
        if !self.read.contains_key(task_id) {
            self.read.insert(task_id.to_owned(), attachments.to_vec());
            self.known_fresh.insert(task_id.to_owned());
        }
    }

    /// Whether the Attachments of the Task `task_id` were read since the board opened, so that
    /// the addresses of their files work.
    pub fn is_fresh(&self, task_id: &str) -> bool {
        self.read.contains_key(task_id) && !self.recalled.contains(task_id)
    }

    /// Whether the Attachments of the Task `task_id` were asked for already.
    pub fn is_asked(&self, task_id: &str) -> bool {
        self.asked.contains(task_id)
    }

    /// Whether the read of the Task `task_id` waits or is in flight.
    pub fn is_pending(&self, task_id: &str) -> bool {
        self.in_flight.contains_key(task_id)
            || self.waiting.iter().any(|waiting| waiting == task_id)
    }

    /// Queues the read of the Task `task_id`, unless it was asked for already or another board
    /// read it moments ago.
    pub fn ask(&mut self, task_id: &str) {
        if self.asked.insert(task_id.to_owned()) && !self.known_fresh.remove(task_id) {
            self.waiting.push_back(task_id.to_owned());
        }
    }

    /// Queues another read of the Task `task_id`, which changed since it was asked for, in
    /// place of the one in flight. A Task never asked for is left until its card shows, which
    /// then reads it.
    pub fn ask_again(&mut self, task_id: &str) {
        if !self.asked.contains(task_id) {
            self.known_fresh.remove(task_id);
            return;
        }
        self.in_flight.remove(task_id);
        if !self.waiting.iter().any(|waiting| waiting == task_id) {
            self.waiting.push_back(task_id.to_owned());
        }
    }

    /// The Task to read next, unless the reads are held or enough are in flight.
    pub fn next(&mut self) -> Option<String> {
        if self.hold.is_some() || self.in_flight.len() >= READS_AT_ONCE {
            return None;
        }
        self.waiting.pop_front()
    }

    /// Keeps `read`, the read of the Task `task_id` in flight.
    pub fn start(&mut self, task_id: String, read: Task<()>) {
        self.in_flight.insert(task_id, read);
    }

    /// Takes in the Attachments of the Task `task_id`, with the addresses ClickUp gives their
    /// files now, and returns whether its card may show something else: other files than it was
    /// known to have, or files recalled whose addresses work again. The same files at new
    /// addresses show nothing else: ClickUp signs each address anew at each read.
    pub fn finish(&mut self, task_id: &str, attachments: Vec<Attachment>) -> bool {
        self.in_flight.remove(task_id);
        let same_files = same_files(self.of(task_id).unwrap_or_default(), &attachments);
        let recalled = self.recalled.remove(task_id);
        let shows_something_else = !same_files || (recalled && !attachments.is_empty());
        self.read.insert(task_id.to_owned(), attachments);
        shows_something_else
    }

    /// Adds `attachment`, just attached here, to those the Task `task_id` is known to have, and
    /// returns whether its card may show something else. A Task not read yet is left to its read.
    pub fn add(&mut self, task_id: &str, attachment: Attachment) -> bool {
        let Some(known) = self.read.get_mut(task_id) else {
            return false;
        };
        if known.iter().any(|known| known.id == attachment.id) {
            return false;
        }
        known.push(attachment);
        true
    }

    /// Notes that the read of the Task `task_id` failed: it keeps the Attachments it was
    /// known to have.
    pub fn fail(&mut self, task_id: &str) {
        self.in_flight.remove(task_id);
    }

    /// Holds the reads until `release` ends, as ClickUp refused the read of the Task `task_id`
    /// for its rate limit: that Task is read first once they resume.
    pub fn hold(&mut self, task_id: &str, release: Task<()>) {
        self.in_flight.remove(task_id);
        self.waiting.push_front(task_id.to_owned());
        self.hold = Some(release);
    }

    /// Ends the hold of the reads.
    pub fn release(&mut self) {
        self.hold = None;
    }
}

/// Whether `known` and `read` are the same files in the same order, whatever their addresses.
fn same_files(known: &[Attachment], read: &[Attachment]) -> bool {
    known.len() == read.len()
        && known
            .iter()
            .zip(read)
            .all(|(known, read)| known.id == read.id && known.name == read.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(id: &str) -> Attachment {
        Attachment {
            id: id.to_owned(),
            name: format!("{id}.png"),
            extension: Some("png".to_owned()),
            url: format!("https://attachments.example/{id}.png"),
            thumbnail_url: None,
        }
    }

    /// Starts every read that may start, and returns the Tasks they read.
    fn start_all(reads: &mut AttachmentReads) -> Vec<String> {
        let mut started = Vec::new();
        while let Some(task_id) = reads.next() {
            reads.start(task_id.clone(), Task::ready(()));
            started.push(task_id);
        }
        started
    }

    #[test]
    fn a_task_is_read_once_however_often_it_is_asked_for() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        reads.ask("a");

        assert_eq!(start_all(&mut reads), ["a"]);
    }

    #[test]
    fn only_a_few_tasks_are_read_at_once() {
        let mut reads = AttachmentReads::default();
        let task_ids: Vec<String> = (0..READS_AT_ONCE + 3)
            .map(|task| task.to_string())
            .collect();
        for task_id in &task_ids {
            reads.ask(task_id);
        }

        assert_eq!(start_all(&mut reads), task_ids[..READS_AT_ONCE]);
    }

    #[test]
    fn the_next_task_is_read_once_a_read_ends() {
        let mut reads = AttachmentReads::default();
        let task_ids: Vec<String> = (0..=READS_AT_ONCE).map(|task| task.to_string()).collect();
        for task_id in &task_ids {
            reads.ask(task_id);
        }
        start_all(&mut reads);

        reads.finish(&task_ids[1], Vec::new());

        assert_eq!(start_all(&mut reads), task_ids[READS_AT_ONCE..]);
    }

    #[test]
    fn a_task_without_attachments_shows_nothing_else_once_read() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        start_all(&mut reads);

        assert!(!reads.finish("a", Vec::new()));
    }

    #[test]
    fn the_attachments_read_are_those_of_the_task() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        start_all(&mut reads);

        let changed = reads.finish("a", vec![attachment("shot")]);

        assert!(changed);
        assert_eq!(reads.of("a"), Some([attachment("shot")].as_slice()));
    }

    #[test]
    fn a_task_shows_the_attachments_recalled_and_is_still_read() {
        let mut reads = AttachmentReads::default();

        reads.recall("a", &[attachment("shot")]);
        reads.ask("a");

        assert_eq!(reads.of("a"), Some([attachment("shot")].as_slice()));
        assert_eq!(start_all(&mut reads), ["a"]);
    }

    #[test]
    fn the_attachments_read_stand_over_those_recalled_later() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        start_all(&mut reads);
        reads.finish("a", vec![attachment("new")]);

        reads.recall("a", &[attachment("old")]);

        assert_eq!(reads.of("a"), Some([attachment("new")].as_slice()));
    }

    #[test]
    fn the_same_files_read_at_new_addresses_show_nothing_else() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        start_all(&mut reads);
        reads.finish("a", vec![attachment("shot")]);
        // ClickUp signs the address of a file anew at each read.
        let signed_anew = Attachment {
            url: "https://attachments.example/shot.png?authz_token=other".to_owned(),
            ..attachment("shot")
        };

        let changed = reads.finish("a", vec![signed_anew.clone()]);

        assert!(!changed);
        assert_eq!(reads.of("a"), Some([signed_anew].as_slice()));
    }

    #[test]
    fn attachments_recalled_are_not_fresh_until_their_task_is_read() {
        let mut reads = AttachmentReads::default();
        reads.recall("a", &[attachment("shot")]);
        let recalled = reads.is_fresh("a");
        reads.ask("a");
        start_all(&mut reads);

        let shows_something_else = reads.finish("a", vec![attachment("shot")]);

        assert_eq!(
            (recalled, shows_something_else, reads.is_fresh("a")),
            (false, true, true)
        );
    }

    #[test]
    fn a_task_another_board_read_moments_ago_shows_its_attachments_without_a_read() {
        let mut reads = AttachmentReads::default();

        reads.recall_fresh("a", &[attachment("shot")]);
        reads.ask("a");

        assert_eq!(start_all(&mut reads), Vec::<String>::new());
        assert_eq!(reads.of("a"), Some([attachment("shot")].as_slice()));
        assert!(reads.is_fresh("a"));
    }

    #[test]
    fn a_task_read_moments_ago_that_changed_since_is_read_once_its_card_shows() {
        let mut reads = AttachmentReads::default();
        reads.recall_fresh("a", &[attachment("shot")]);

        reads.ask_again("a");
        reads.ask("a");

        assert_eq!(start_all(&mut reads), ["a"]);
    }

    #[test]
    fn a_task_read_moments_ago_is_read_again_once_it_changes() {
        let mut reads = AttachmentReads::default();
        reads.recall_fresh("a", &[attachment("shot")]);
        reads.ask("a");

        reads.ask_again("a");

        assert_eq!(start_all(&mut reads), ["a"]);
    }

    #[test]
    fn a_failed_read_is_not_tried_again() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        start_all(&mut reads);
        reads.fail("a");

        reads.ask("a");

        assert_eq!(start_all(&mut reads), Vec::<String>::new());
    }

    #[test]
    fn a_task_that_changed_is_read_again_and_keeps_its_attachments_meanwhile() {
        let mut reads = AttachmentReads::default();
        reads.ask("a");
        start_all(&mut reads);
        reads.finish("a", vec![attachment("shot")]);

        reads.ask_again("a");

        assert_eq!(reads.of("a"), Some([attachment("shot")].as_slice()));
        assert_eq!(start_all(&mut reads), ["a"]);
    }

    #[test]
    fn a_task_that_changed_before_its_card_showed_is_not_read() {
        let mut reads = AttachmentReads::default();

        reads.ask_again("a");

        assert_eq!(start_all(&mut reads), Vec::<String>::new());
    }

    #[test]
    fn held_reads_resume_with_the_task_clickup_refused() {
        let mut reads = AttachmentReads::default();
        for task_id in ["a", "b", "c"] {
            reads.ask(task_id);
        }
        start_all(&mut reads);
        reads.hold("c", Task::ready(()));
        let while_held = start_all(&mut reads);

        reads.release();

        assert_eq!(while_held, Vec::<String>::new());
        assert_eq!(start_all(&mut reads), ["c"]);
    }
}
