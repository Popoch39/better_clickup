//! The Mention being typed in a composer: an "@" at the start of a word, and what follows it up to
//! the caret, which the Mention picker narrows its choices with.

use std::ops::Range;

/// The longest query the picker follows: past it, the "@" is taken for plain text.
const MAX_QUERY_LEN: usize = 48;

/// The Mention typed right before the caret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedMention {
    /// Where its "@" sits in the text, in bytes.
    pub at: usize,
    /// What follows the "@", up to the caret.
    pub query: String,
}

impl TypedMention {
    /// The Mention typed right before `caret` in `text`, if any: an "@" that starts a word,
    /// outside the Mentions already picked (`tokens`), followed by no blank up to the caret.
    pub fn at_caret(text: &str, caret: usize, tokens: &[Range<usize>]) -> Option<Self> {
        let before = text.get(..caret)?;
        let at = before.rfind('@')?;
        let query = &before[at + 1..];
        let starts_word = before[..at]
            .chars()
            .next_back()
            .is_none_or(|previous| previous.is_whitespace() || "([{\"'".contains(previous));
        let in_token = tokens.iter().any(|token| token.contains(&at));
        let typed = starts_word
            && !in_token
            && query.len() <= MAX_QUERY_LEN
            && !query.chars().any(char::is_whitespace);
        typed.then(|| Self {
            at,
            query: query.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Option<TypedMention> {
        TypedMention::at_caret(text, text.len(), &[])
    }

    #[test]
    fn an_at_sign_alone_opens_an_empty_query() {
        assert_eq!(
            typed("Thanks @"),
            Some(TypedMention {
                at: 7,
                query: String::new()
            })
        );
    }

    #[test]
    fn what_follows_the_at_sign_up_to_the_caret_is_the_query() {
        assert_eq!(
            TypedMention::at_caret("@maya and", 5, &[]).map(|typed| typed.query),
            Some("maya".to_owned())
        );
    }

    #[test]
    fn a_blank_after_the_at_sign_ends_the_mention() {
        assert_eq!(typed("Ask @maya about it"), None);
    }

    #[test]
    fn an_at_sign_inside_a_word_is_no_mention() {
        assert_eq!(typed("mail me at ada@example"), None);
    }

    #[test]
    fn an_at_sign_after_an_opening_bracket_starts_a_mention() {
        assert_eq!(typed("(@ada").map(|typed| typed.at), Some(1));
    }

    #[test]
    fn a_mention_already_picked_is_not_typed_again() {
        assert_eq!(
            TypedMention::at_caret("@Ada", 4, std::slice::from_ref(&(0..4))),
            None
        );
    }
}
