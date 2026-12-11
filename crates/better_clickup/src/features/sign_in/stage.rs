//! What the sign-in form shows: the step the user is on, or where the sign-in they started stands.

use crate::session::SignInMethod;

/// The step of the form the user picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The ways to sign in: through ClickUp, or with a token.
    Choose,
    /// The field to paste a Personal API Token in.
    Token,
}

/// What the form shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Choose,
    Token,
    /// The user authorizes the OAuth App in the browser.
    Authorizing,
    /// The Gateway checks the Personal API Token with ClickUp.
    CheckingToken,
    /// The Session is open: the screen is about to give way to the shell.
    SignedIn,
}

impl Stage {
    /// The stage the form shows on `step`, while a sign-in is under way through `signing_in`,
    /// or once `signed_in`.
    pub(super) fn of(step: Step, signing_in: Option<SignInMethod>, signed_in: bool) -> Self {
        if signed_in {
            return Self::SignedIn;
        }
        match (signing_in, step) {
            (Some(SignInMethod::OAuth), _) => Self::Authorizing,
            (Some(SignInMethod::PersonalApiToken), _) => Self::CheckingToken,
            // A Session restored at launch shows no form: the window stays empty meanwhile.
            (Some(SignInMethod::StoredSessionToken) | None, Step::Choose) => Self::Choose,
            (Some(SignInMethod::StoredSessionToken) | None, Step::Token) => Self::Token,
        }
    }

    /// The key of the content of this stage: each new stage rises in.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Choose => "sign-in-choose",
            Self::Token => "sign-in-token",
            Self::Authorizing => "sign-in-authorizing",
            Self::CheckingToken => "sign-in-checking-token",
            Self::SignedIn => "sign-in-signed-in",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_step_the_user_is_on_while_no_sign_in_runs() {
        assert_eq!(Stage::of(Step::Token, None, false), Stage::Token);
    }

    #[test]
    fn waits_for_the_browser_while_an_oauth_sign_in_runs() {
        let stage = Stage::of(Step::Choose, Some(SignInMethod::OAuth), false);

        assert_eq!(stage, Stage::Authorizing);
    }

    #[test]
    fn checks_the_token_while_a_token_sign_in_runs() {
        let stage = Stage::of(Step::Token, Some(SignInMethod::PersonalApiToken), false);

        assert_eq!(stage, Stage::CheckingToken);
    }

    #[test]
    fn says_the_session_is_open_once_signed_in() {
        assert_eq!(Stage::of(Step::Token, None, true), Stage::SignedIn);
    }
}
