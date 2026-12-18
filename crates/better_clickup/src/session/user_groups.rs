//! The User groups of each Workspace, read once per Workspace and Session: those the Authorized
//! User belongs to, so that a Mention of one of them concerns the Authorized User as a Mention of
//! them does, and all of them, which the composer offers to Mention.
//!
//! No gpui and no network: the Session sends the read this module asks for, and hands in its
//! answer.

use std::collections::HashMap;
use std::rc::Rc;

use clickup::{Error, User, UserGroup};

/// Where the read of the User groups of one Workspace stands.
enum Read {
    /// Sent, its answer awaited.
    Running,
    /// Answered: the User groups of the Workspace, and those of the Authorized User among them;
    /// none when the read failed.
    Done {
        all: Rc<[UserGroup]>,
        mine: Rc<[UserGroup]>,
    },
}

/// The User groups of the Authorized User in each Workspace read in the Session.
#[derive(Default)]
pub(super) struct UserGroups {
    reads: HashMap<String, Read>,
}

impl UserGroups {
    /// Whether the User groups of the Workspace `workspace_id` are still to read: they were
    /// neither read nor asked for yet.
    pub(super) fn to_read(&self, workspace_id: &str) -> bool {
        !self.reads.contains_key(workspace_id)
    }

    /// Notes that the read of the User groups of `workspace_id` was sent.
    pub(super) fn start(&mut self, workspace_id: &str) {
        self.reads.insert(workspace_id.to_owned(), Read::Running);
    }

    /// Takes in the answer to the read of the User groups of `workspace_id`, telling apart those
    /// `me`, the Authorized User, belongs to. A rate limit leaves them to read again; any other
    /// failure leaves the Workspace without User groups for the Session.
    pub(super) fn finish(
        &mut self,
        workspace_id: &str,
        result: Result<Vec<UserGroup>, Error>,
        me: &User,
    ) {
        let all: Rc<[UserGroup]> = match result {
            Ok(groups) => groups.into(),
            Err(Error::RateLimited { .. }) => {
                self.reads.remove(workspace_id);
                return;
            }
            Err(_) => Rc::from([]),
        };
        let mine = all
            .iter()
            .filter(|group| group.has_member(me))
            .cloned()
            .collect();
        self.reads
            .insert(workspace_id.to_owned(), Read::Done { all, mine });
    }

    /// The User groups of the Authorized User in `workspace_id`, as far as they are read.
    pub(super) fn of(&self, workspace_id: &str) -> Rc<[UserGroup]> {
        match self.reads.get(workspace_id) {
            Some(Read::Done { mine, .. }) => Rc::clone(mine),
            Some(Read::Running) | None => Rc::from([]),
        }
    }

    /// The User groups of the Authorized User in `workspace_id` once their read is answered,
    /// none when it failed; `None` until then, so that the watch waits for them.
    pub(super) fn known_of(&self, workspace_id: &str) -> Option<Rc<[UserGroup]>> {
        match self.reads.get(workspace_id) {
            Some(Read::Done { mine, .. }) => Some(Rc::clone(mine)),
            Some(Read::Running) | None => None,
        }
    }

    /// Every User group of `workspace_id`, as far as they are read.
    pub(super) fn all_of(&self, workspace_id: &str) -> Rc<[UserGroup]> {
        match self.reads.get(workspace_id) {
            Some(Read::Done { all, .. }) => Rc::clone(all),
            Some(Read::Running) | None => Rc::from([]),
        }
    }
}

#[cfg(test)]
mod tests {
    use clickup::{Error, User, UserGroup};

    use super::UserGroups;

    fn user(id: &str) -> User {
        User {
            id: id.to_owned(),
            username: format!("User {id}"),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    fn me() -> User {
        user("7")
    }

    fn group(id: &str, members: &[&str]) -> UserGroup {
        UserGroup {
            id: id.to_owned(),
            name: format!("Group {id}"),
            members: members.iter().map(|id| user(id)).collect(),
        }
    }

    fn ids(groups: &[UserGroup]) -> Vec<&str> {
        groups.iter().map(|group| group.id.as_str()).collect()
    }

    /// The User groups of Workspace `1`, read and answered with `result`.
    fn read_with(result: Result<Vec<UserGroup>, Error>) -> UserGroups {
        let mut groups = UserGroups::default();
        groups.start("1");
        groups.finish("1", result, &me());
        groups
    }

    fn refusal() -> Error {
        Error::Api {
            status: 403,
            message: None,
            code: None,
        }
    }

    #[test]
    fn the_user_groups_of_a_workspace_are_to_read_until_their_read_is_sent() {
        let mut groups = UserGroups::default();
        assert!(groups.to_read("1"));

        groups.start("1");

        assert!(!groups.to_read("1"));
    }

    #[test]
    fn the_user_groups_of_a_workspace_are_read_once_per_session() {
        let groups = read_with(Ok(vec![group("a", &["7"])]));

        assert!(!groups.to_read("1"));
    }

    #[test]
    fn only_the_user_groups_the_authorized_user_belongs_to_are_kept() {
        let groups = read_with(Ok(vec![
            group("a", &["3", "7"]),
            group("b", &["3"]),
            group("c", &["7"]),
        ]));

        assert_eq!(ids(&groups.of("1")), ["a", "c"]);
    }

    #[test]
    fn every_user_group_of_the_workspace_is_kept_to_mention() {
        let groups = read_with(Ok(vec![group("a", &["3", "7"]), group("b", &["3"])]));

        assert_eq!(ids(&groups.all_of("1")), ["a", "b"]);
    }

    #[test]
    fn the_user_groups_of_another_workspace_are_still_to_read() {
        let groups = read_with(Ok(vec![group("a", &["7"])]));

        assert!(groups.to_read("2"));
        assert!(groups.of("2").is_empty());
    }

    #[test]
    fn a_workspace_whose_user_groups_are_not_read_yet_has_none() {
        let mut groups = UserGroups::default();
        groups.start("1");

        assert!(groups.of("1").is_empty());
    }

    #[test]
    fn a_refused_read_leaves_the_workspace_without_user_groups_and_is_not_sent_again() {
        let groups = read_with(Err(refusal()));

        assert!(groups.of("1").is_empty());
        assert!(!groups.to_read("1"));
    }

    #[test]
    fn the_user_groups_of_a_workspace_are_unknown_while_their_read_runs() {
        let mut groups = UserGroups::default();
        groups.start("1");

        assert!(groups.known_of("1").is_none());
    }

    #[test]
    fn the_user_groups_read_are_known() {
        let groups = read_with(Ok(vec![group("a", &["7"]), group("b", &["3"])]));

        assert_eq!(groups.known_of("1").as_deref().map(ids), Some(vec!["a"]));
    }

    #[test]
    fn a_refused_read_makes_the_user_groups_known_as_none() {
        let groups = read_with(Err(refusal()));

        assert_eq!(groups.known_of("1").map(|known| known.len()), Some(0));
    }

    #[test]
    fn a_rate_limited_read_leaves_the_user_groups_unknown() {
        let groups = read_with(Err(Error::RateLimited { reset_at: None }));

        assert!(groups.known_of("1").is_none());
    }

    #[test]
    fn a_rate_limited_read_is_to_send_again() {
        let groups = read_with(Err(Error::RateLimited { reset_at: None }));

        assert!(groups.to_read("1"));
    }
}
