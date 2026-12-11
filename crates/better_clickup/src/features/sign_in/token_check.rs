//! A first look at a Personal API Token before it is sent: ClickUp's start with `pk_`.

/// What the form makes of the token in its field before sending it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TokenCheck {
    /// It looks like a Personal API Token: it can be sent.
    Plausible,
    /// The field is empty.
    Empty,
    /// It does not look like a Personal API Token.
    Malformed,
}

/// The prefix of every Personal API Token.
pub(super) const TOKEN_PREFIX: &str = "pk_";
/// The fewest characters after the prefix a token has.
const MIN_BODY_LENGTH: usize = 8;

/// Looks at `token`, as pasted, before it is sent to the Gateway.
pub(super) fn check_token(token: &str) -> TokenCheck {
    let token = token.trim();
    if token.is_empty() {
        return TokenCheck::Empty;
    }
    let plausible = token.strip_prefix(TOKEN_PREFIX).is_some_and(|body| {
        body.len() >= MIN_BODY_LENGTH
            && body
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
    });
    if plausible {
        TokenCheck::Plausible
    } else {
        TokenCheck::Malformed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_personal_api_token_with_spaces_around() {
        let check = check_token("  pk_81234_TESTPERSONALTOKEN \n");

        assert_eq!(check, TokenCheck::Plausible);
    }

    #[test]
    fn calls_a_blank_field_empty() {
        assert_eq!(check_token("   "), TokenCheck::Empty);
    }

    #[test]
    fn refuses_a_token_without_its_prefix() {
        assert_eq!(
            check_token("81234_TESTPERSONALTOKEN"),
            TokenCheck::Malformed
        );
    }

    #[test]
    fn refuses_a_token_too_short_to_be_one() {
        assert_eq!(check_token("pk_1234"), TokenCheck::Malformed);
    }

    #[test]
    fn refuses_a_token_with_characters_tokens_never_have() {
        assert_eq!(check_token("pk_81234 TEST-TOKEN"), TokenCheck::Malformed);
    }
}
