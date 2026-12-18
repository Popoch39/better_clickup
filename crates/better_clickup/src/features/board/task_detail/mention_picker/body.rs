//! What a composer holds, its text and the tokens of its Mentions, as the body of a Comment to
//! post, and a body ClickUp refused back into the composer.

use clickup::{CommentBody, Mention};
use gpui_kit::component::input::InputContent;

use super::choices::{mentioned_by, token_of};

/// The body to post for `content`: its text, each token the picker made a Mention.
pub fn body_of(content: &InputContent) -> CommentBody {
    let mentions = content
        .tokens()
        .iter()
        .filter_map(|span| {
            let token = span.token();
            let mentioned = mentioned_by(token)?;
            Some(Mention {
                mentioned,
                name: token.text().trim_start_matches('@').to_owned(),
                range: span.range(),
            })
        })
        .collect();
    CommentBody {
        text: content.text().to_string(),
        mentions,
    }
}

/// The content that gives `body` back to edit, its Mentions as tokens again. A Mention that does
/// not fit the text stays plain text.
pub fn content_of(body: &CommentBody) -> InputContent {
    body.mentions
        .iter()
        .fold(InputContent::new(body.text.clone()), |content, mention| {
            let Some(token) = token_of(&mention.mentioned, &mention.name) else {
                return content;
            };
            content
                .clone()
                .with_token(mention.range.clone(), token)
                .unwrap_or(content)
        })
}

#[cfg(test)]
mod tests {
    use clickup::Mentioned;

    use super::*;
    use crate::features::board::fixtures::user;
    use crate::features::board::task_detail::mention_picker::choices::Choice;

    /// "Thanks @Ada!" with Ada picked.
    fn thanks_ada() -> InputContent {
        InputContent::new("Thanks @Ada!")
            .with_token(7..11, Choice::Member(user("183", "Ada")).token())
            .expect("the token fits its text")
    }

    #[test]
    fn a_picked_mention_is_posted_where_it_sits_in_the_text() {
        let expected = CommentBody {
            text: "Thanks @Ada!".to_owned(),
            mentions: vec![Mention {
                mentioned: Mentioned::User("183".to_owned()),
                name: "Ada".to_owned(),
                range: 7..11,
            }],
        };
        assert_eq!(body_of(&thanks_ada()), expected);
    }

    #[test]
    fn text_without_tokens_is_posted_as_plain_text() {
        assert_eq!(
            body_of(&InputContent::new("On it.")),
            CommentBody::plain("On it.")
        );
    }

    #[test]
    fn a_refused_body_comes_back_with_its_mentions_as_tokens() {
        assert_eq!(content_of(&body_of(&thanks_ada())), thanks_ada());
    }
}
