//! Who a Task is assigned to, in words, as the drawer and the sheet tell it.

use clickup::User;

/// The names of the people a Task is assigned to, in their order, or that nobody is.
pub fn assignee_names(assignees: &[User]) -> String {
    if assignees.is_empty() {
        return "Unassigned".to_owned();
    }
    assignees
        .iter()
        .map(|assignee| assignee.username.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(username: &str) -> User {
        User {
            id: username.to_owned(),
            username: username.to_owned(),
            initials: None,
            color: None,
            avatar_url: None,
        }
    }

    #[test]
    fn names_the_assignees_in_their_order() {
        let assignees = [user("Maya Chen"), user("Theo Martin")];
        assert_eq!(assignee_names(&assignees), "Maya Chen, Theo Martin");
        assert_eq!(assignee_names(&assignees[..1]), "Maya Chen");
    }

    #[test]
    fn says_when_nobody_is_assigned() {
        assert_eq!(assignee_names(&[]), "Unassigned");
    }
}
