//! Whom the Mention picker offers for a query: the members of the List, then the User groups of
//! the Workspace, those whose name holds the query whatever its case and its accents, as the
//! Filter matches names. Each choice turns into the token the composer shows for it, and back.

use clickup::{Mentioned, User, UserGroup};
use gpui_kit::component::input::InlineToken;

use crate::features::board::state::Members;
use crate::features::board::task_detail::assignee_menu::MembersState;
use crate::fold::fold;

/// What starts the id of the token of a member, then of a User group, before its identifier.
const MEMBER_PREFIX: &str = "member:";
const USER_GROUP_PREFIX: &str = "group:";

/// Someone the picker offers to Mention.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Member(User),
    UserGroup(UserGroup),
}

impl Choice {
    /// The name it shows, which its Mention bears after the "@".
    pub fn name(&self) -> &str {
        match self {
            Self::Member(user) => &user.username,
            Self::UserGroup(group) => &group.name,
        }
    }

    /// What stays apart from the others in the list: its kind and its identifier.
    pub fn key(&self) -> String {
        match self {
            Self::Member(user) => format!("{MEMBER_PREFIX}{}", user.id),
            Self::UserGroup(group) => format!("{USER_GROUP_PREFIX}{}", group.id),
        }
    }

    /// The token the composer shows for its Mention: "@" and its name, which the posted Comment
    /// bears too.
    pub fn token(&self) -> InlineToken {
        InlineToken::new(self.key(), format!("@{}", self.name()))
    }
}

/// Whom a token of the composer Mentions, read back from its id; none for a token the picker did
/// not make.
pub fn mentioned_by(token: &InlineToken) -> Option<Mentioned> {
    let id = token.id();
    if let Some(user_id) = id.strip_prefix(MEMBER_PREFIX) {
        return Some(Mentioned::User(user_id.to_owned()));
    }
    id.strip_prefix(USER_GROUP_PREFIX)
        .map(|group_id| Mentioned::UserGroup(group_id.to_owned()))
}

/// The token of a Mention of a posted body, to give it back to edit; none for a Mention ClickUp
/// could not tell, which stays plain text.
pub fn token_of(mentioned: &Mentioned, name: &str) -> Option<InlineToken> {
    let id = match mentioned {
        Mentioned::User(id) => format!("{MEMBER_PREFIX}{id}"),
        Mentioned::UserGroup(id) => format!("{USER_GROUP_PREFIX}{id}"),
        Mentioned::Unidentified => return None,
    };
    Some(InlineToken::new(id, format!("@{name}")))
}

/// The choices a query keeps, members first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choices {
    choices: Vec<Choice>,
    members: MembersState,
}

impl Choices {
    /// The `members` of the List, then the `user_groups` of the Workspace, whose name holds
    /// `query`, whatever its case, its accents and the blanks around it.
    pub fn of(members: Option<&Members>, user_groups: &[UserGroup], query: &str) -> Self {
        let needle = fold(query.trim());
        let kept = |name: &str| needle.is_empty() || fold(name).contains(&needle);
        let (state, members) = match members {
            Some(Members::Loaded(members)) => (MembersState::Loaded, members.as_slice()),
            Some(Members::Failed) => (MembersState::Failed, [].as_slice()),
            Some(Members::Loading) | None => (MembersState::Loading, [].as_slice()),
        };
        let members = members
            .iter()
            .filter(|user| kept(&user.username))
            .cloned()
            .map(Choice::Member);
        let groups = user_groups
            .iter()
            .filter(|group| kept(&group.name))
            .cloned()
            .map(Choice::UserGroup);
        Self {
            choices: members.chain(groups).collect(),
            members: state,
        }
    }

    pub fn len(&self) -> usize {
        self.choices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Choice> {
        self.choices.get(index)
    }

    pub fn members(&self) -> MembersState {
        self.members
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::user;

    fn group(id: &str, name: &str) -> UserGroup {
        UserGroup {
            id: id.to_owned(),
            name: name.to_owned(),
            members: Vec::new(),
        }
    }

    fn names(choices: &Choices) -> Vec<&str> {
        (0..choices.len())
            .filter_map(|index| choices.get(index))
            .map(Choice::name)
            .collect()
    }

    /// Ada, Élodie and Grace members of the List; Design and Engineering User groups.
    fn choices(query: &str) -> Choices {
        let members = Members::Loaded(vec![
            user("1", "Ada"),
            user("2", "Élodie"),
            user("3", "Grace"),
        ]);
        let groups = [group("g1", "Design"), group("g2", "Engineering")];
        Choices::of(Some(&members), &groups, query)
    }

    #[test]
    fn an_empty_query_offers_the_members_then_the_user_groups() {
        assert_eq!(
            names(&choices("")),
            ["Ada", "Élodie", "Grace", "Design", "Engineering"]
        );
    }

    #[test]
    fn a_query_keeps_the_names_holding_it_whatever_the_case_and_the_accents() {
        assert_eq!(names(&choices("ELO")), ["Élodie"]);
    }

    #[test]
    fn a_query_narrows_the_user_groups_too() {
        assert_eq!(names(&choices("eng")), ["Engineering"]);
    }

    #[test]
    fn members_still_loading_leave_the_user_groups_offered() {
        let choices = Choices::of(Some(&Members::Loading), &[group("g1", "Design")], "");
        assert_eq!(
            (names(&choices), choices.members()),
            (vec!["Design"], MembersState::Loading)
        );
    }

    #[test]
    fn a_picked_member_reads_back_from_its_token() {
        let token = Choice::Member(user("183", "Ada")).token();
        assert_eq!(
            (token.text().as_ref(), mentioned_by(&token)),
            ("@Ada", Some(Mentioned::User("183".to_owned())))
        );
    }

    #[test]
    fn a_picked_user_group_reads_back_from_its_token() {
        let token = Choice::UserGroup(group("g1", "Design")).token();
        assert_eq!(
            mentioned_by(&token),
            Some(Mentioned::UserGroup("g1".to_owned()))
        );
    }
}
