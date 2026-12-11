//! What the app reads from its environment at startup.

/// Environment variable holding the URL of the Gateway every request goes through.
pub const GATEWAY_URL_VARIABLE: &str = "BETTER_CLICKUP_GATEWAY_URL";
/// The Gateway run on this machine, at the address it listens on by default.
const LOCAL_GATEWAY_URL: &str = "http://127.0.0.1:8920";

/// The URL of the Gateway, read from the environment variable [`GATEWAY_URL_VARIABLE`] through
/// `lookup`: the local Gateway when the variable is unset or blank. Without a trailing slash,
/// since the routes of the Gateway are appended to it.
pub fn gateway_url(lookup: impl Fn(&str) -> Option<String>) -> String {
    lookup(GATEWAY_URL_VARIABLE)
        .map(|url| url.trim().trim_end_matches('/').to_owned())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| LOCAL_GATEWAY_URL.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured(value: &str) -> impl Fn(&str) -> Option<String> {
        move |name| (name == GATEWAY_URL_VARIABLE).then(|| value.to_owned())
    }

    #[test]
    fn goes_through_the_local_gateway_when_none_is_configured() {
        assert_eq!(gateway_url(|_| None), "http://127.0.0.1:8920");
    }

    #[test]
    fn goes_through_the_configured_gateway() {
        let url = gateway_url(configured("https://gateway.example.com"));

        assert_eq!(url, "https://gateway.example.com");
    }

    #[test]
    fn drops_the_trailing_slash_of_the_configured_gateway() {
        let url = gateway_url(configured("https://gateway.example.com/ "));

        assert_eq!(url, "https://gateway.example.com");
    }

    #[test]
    fn goes_through_the_local_gateway_when_the_variable_is_blank() {
        assert_eq!(gateway_url(configured("  ")), "http://127.0.0.1:8920");
    }
}
