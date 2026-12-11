//! What the app reads from its environment at startup.

use clickup::OAuthApp;

/// Environment variable holding the client id of the OAuth App users sign in through.
pub const CLIENT_ID_VARIABLE: &str = "CLICKUP_CLIENT_ID";
/// Environment variable holding the client secret of that OAuth App.
pub const CLIENT_SECRET_VARIABLE: &str = "CLICKUP_CLIENT_SECRET";
/// Environment variable replacing the ClickUp API root, to run against a simulated server.
pub const API_BASE_URL_VARIABLE: &str = "CLICKUP_API_BASE_URL";

/// The OAuth App named by the environment through `lookup`, when both its client id and its
/// client secret are set and not blank.
pub fn oauth_app(lookup: impl Fn(&str) -> Option<String>) -> Option<OAuthApp> {
    let value = |name| set(&lookup, name);
    Some(OAuthApp::new(
        value(CLIENT_ID_VARIABLE)?,
        value(CLIENT_SECRET_VARIABLE)?,
    ))
}

/// The ClickUp API root named by the environment through `lookup`, if any. Without a trailing
/// slash, since the routes of the API are appended to it.
pub fn api_base_url(lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    set(&lookup, API_BASE_URL_VARIABLE).map(|url| url.trim_end_matches('/').to_owned())
}

/// The value of the variable `name` through `lookup`, trimmed; none when it is unset or blank.
fn set(lookup: &impl Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    lookup(name)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured(variables: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let variables: Vec<(String, String)> = variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        move |name| {
            variables
                .iter()
                .find(|(set, _)| set == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn has_an_oauth_app_when_its_client_id_and_secret_are_set() {
        let lookup = configured(&[
            (CLIENT_ID_VARIABLE, "client"),
            (CLIENT_SECRET_VARIABLE, "secret"),
        ]);

        assert!(oauth_app(lookup).is_some());
    }

    #[test]
    fn has_no_oauth_app_without_its_client_secret() {
        let lookup = configured(&[(CLIENT_ID_VARIABLE, "client")]);

        assert!(oauth_app(lookup).is_none());
    }

    #[test]
    fn has_no_oauth_app_with_a_blank_client_id() {
        let lookup = configured(&[
            (CLIENT_ID_VARIABLE, "  "),
            (CLIENT_SECRET_VARIABLE, "secret"),
        ]);

        assert!(oauth_app(lookup).is_none());
    }

    #[test]
    fn reaches_the_public_api_when_no_root_is_configured() {
        assert_eq!(api_base_url(|_| None), None);
    }

    #[test]
    fn drops_the_trailing_slash_of_the_configured_api_root() {
        let lookup = configured(&[(API_BASE_URL_VARIABLE, "http://127.0.0.1:8080/api/ ")]);

        assert_eq!(
            api_base_url(lookup).as_deref(),
            Some("http://127.0.0.1:8080/api")
        );
    }
}
