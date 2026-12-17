//! Whom the assignee menu lists for a query: the assignees of the Task first, then the other
//! members of the List, the authorized user first among them, each kept when the query is part
//! of their name.

use clickup::User;
use gpui_kit::SharedString;

use crate::features::board::state::Members;

/// How far the members of the List are loaded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MembersState {
    #[default]
    Loading,
    Loaded,
    Failed,
}

/// The people the menu lists, as of the last change of the Task, the members or the query.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    assigned: Vec<User>,
    others: Vec<User>,
    members: MembersState,
    /// The id of the user the board acts for, who reads as "You".
    me: String,
    query: SharedString,
}

impl Shown {
    /// Lists `assignees`, then the `members` not among them with `me` first, those whose name
    /// holds `query` whatever its case and the spaces around it.
    pub fn of(assignees: &[User], members: Option<&Members>, me: &str, query: &str) -> Self {
        let needle = query.trim().to_lowercase();
        let kept =
            |user: &&User| needle.is_empty() || user.username.to_lowercase().contains(&needle);
        let assigned = assignees.iter().filter(kept).cloned().collect();
        let (state, others) = match members {
            Some(Members::Loaded(members)) => {
                let mut others: Vec<User> = members
                    .iter()
                    .filter(|member| !assignees.iter().any(|user| user.id == member.id))
                    .filter(kept)
                    .cloned()
                    .collect();
                // Stable: the others keep the order ClickUp gives them.
                others.sort_by_key(|user| user.id != me);
                (MembersState::Loaded, others)
            }
            Some(Members::Failed) => (MembersState::Failed, Vec::new()),
            Some(Members::Loading) | None => (MembersState::Loading, Vec::new()),
        };
        Self {
            assigned,
            others,
            members: state,
            me: me.to_owned(),
            query: query.trim().to_owned().into(),
        }
    }

    pub fn assigned(&self) -> &[User] {
        &self.assigned
    }

    /// The members of the List not assigned.
    pub fn others(&self) -> &[User] {
        &self.others
    }

    pub fn members(&self) -> MembersState {
        self.members
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    pub fn is_me(&self, user: &User) -> bool {
        self.me == user.id
    }

    /// How many people are listed, in both groups.
    pub fn len(&self) -> usize {
        self.assigned.len() + self.others.len()
    }

    /// The person listed at `index`, counting from the first assignee down.
    pub fn get(&self, index: usize) -> Option<&User> {
        match index.checked_sub(self.assigned.len()) {
            None => self.assigned.get(index),
            Some(other) => self.others.get(other),
        }
    }

    /// Where the user `user_id` is listed, if they are.
    pub fn position(&self, user_id: &str) -> Option<usize> {
        self.assigned
            .iter()
            .chain(&self.others)
            .position(|user| user.id == user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::board::fixtures::user;

    fn names(users: &[User]) -> Vec<&str> {
        users.iter().map(|user| user.username.as_str()).collect()
    }

    /// Ada assigned; Ada, Alan, Grace and Linus members of the List.
    fn shown(me: &str, query: &str) -> Shown {
        let assignees = [user("1", "Ada")];
        let members = Members::Loaded(vec![
            user("1", "Ada"),
            user("2", "Alan"),
            user("3", "Grace"),
            user("4", "Linus"),
        ]);
        Shown::of(&assignees, Some(&members), me, query)
    }

    #[test]
    fn the_others_are_the_members_not_assigned() {
        assert_eq!(names(shown("9", "").others()), ["Alan", "Grace", "Linus"]);
    }

    #[test]
    fn the_authorized_user_comes_first_among_the_others() {
        assert_eq!(names(shown("3", "").others()), ["Grace", "Alan", "Linus"]);
    }

    #[test]
    fn a_query_keeps_the_people_whose_name_holds_it_whatever_its_case() {
        let shown = shown("9", " A ");
        assert_eq!(
            (names(shown.assigned()), names(shown.others())),
            (vec!["Ada"], vec!["Alan", "Grace"])
        );
    }

    #[test]
    fn people_are_counted_from_the_first_assignee_down() {
        assert_eq!(
            shown("9", "").get(1).map(|user| user.id.as_str()),
            Some("2")
        );
    }

    #[test]
    fn the_position_of_a_person_counts_the_assignees_first() {
        assert_eq!(shown("9", "").position("4"), Some(3));
    }

    #[test]
    fn members_not_loaded_list_the_assignees_alone() {
        let shown = Shown::of(&[user("1", "Ada")], Some(&Members::Loading), "9", "");
        assert_eq!((shown.len(), shown.members()), (1, MembersState::Loading));
    }
}
