//! How many replies a Comment has, as the drawer tells it under the Comment.

/// "1 reply", "3 replies", or nothing when there is none to tell of.
pub fn replies_label(count: u32) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 reply".to_owned()),
        count => Some(format!("{count} replies")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_nothing_for_a_comment_without_replies() {
        assert_eq!(replies_label(0), None);
    }

    #[test]
    fn says_one_reply_in_the_singular() {
        assert_eq!(replies_label(1).as_deref(), Some("1 reply"));
    }

    #[test]
    fn counts_several_replies_in_the_plural() {
        assert_eq!(replies_label(2).as_deref(), Some("2 replies"));
        assert_eq!(replies_label(14).as_deref(), Some("14 replies"));
    }
}
