use std::fmt;

use url::Url;
use uuid::Uuid;

use crate::{GitHubError, html_url};

const DEVELOPMENT_CLIENT_ID: &str = "3a723b10ac5575cc5bb9";
const DEVELOPMENT_CLIENT_SECRET: &str = "22c34d87789a365981ed921352a7b9a8c3f69d54";
pub const DEVELOPMENT_AUTH_PROTOCOL: &str = "x-github-desktop-dev-auth";
pub const RELEASE_AUTH_PROTOCOL: &str = "x-github-desktop-auth";
pub const OAUTH_SCOPES: [&str; 3] = ["repo", "user", "workflow"];
const AUTHORIZE_PATH: &str = "/login/oauth/authorize";

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct OAuthApplication {
    client_id: &'static str,
    client_secret: &'static str,
    callback_protocol: &'static str,
}

const fn non_empty(value: Option<&'static str>) -> Option<&'static str> {
    match value {
        Some(text) if !text.is_empty() => Some(text),
        Some(_) | None => None,
    }
}

impl OAuthApplication {
    pub const fn current() -> Self {
        let client_id = match non_empty(option_env!("DESKTOP_OAUTH_CLIENT_ID")) {
            Some(id) => id,
            None => DEVELOPMENT_CLIENT_ID,
        };
        match non_empty(option_env!("DESKTOP_OAUTH_CLIENT_SECRET")) {
            Some(secret) => Self {
                client_id,
                client_secret: secret,
                callback_protocol: RELEASE_AUTH_PROTOCOL,
            },
            None => Self {
                client_id,
                client_secret: DEVELOPMENT_CLIENT_SECRET,
                callback_protocol: DEVELOPMENT_AUTH_PROTOCOL,
            },
        }
    }

    pub const fn unregistered() -> Self {
        Self {
            client_id: "",
            client_secret: "",
            callback_protocol: DEVELOPMENT_AUTH_PROTOCOL,
        }
    }

    pub const fn client_id(&self) -> &'static str {
        self.client_id
    }

    pub const fn client_secret(&self) -> &'static str {
        self.client_secret
    }

    pub const fn callback_protocol(&self) -> &'static str {
        self.callback_protocol
    }

    pub fn authorization_url(
        &self,
        endpoint: &str,
        state: &OAuthState,
        login: Option<&str>,
    ) -> Result<String, GitHubError> {
        let base = Url::parse(&html_url(endpoint)).map_err(|_| GitHubError::InvalidUrl)?;
        let mut url = base
            .join(AUTHORIZE_PATH)
            .map_err(|_| GitHubError::InvalidUrl)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("client_id", self.client_id)
                .append_pair("scope", &OAUTH_SCOPES.join(" "))
                .append_pair("state", state.as_str());
            match login {
                None => query.append_pair("prompt", "select_account"),
                Some(login) => query
                    .append_pair("login", login)
                    .append_pair("allow_signup", "false"),
            };
        }
        Ok(url.into())
    }
}

impl fmt::Debug for OAuthApplication {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthApplication")
            .field("client_id", &self.client_id)
            .field("callback_protocol", &self.callback_protocol)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OAuthState(String);

impl OAuthState {
    pub fn generate() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for OAuthState {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(url: &str) -> Vec<(String, String)> {
        Url::parse(url)
            .unwrap()
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect()
    }

    fn value<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn asks_which_account_to_use_when_no_login_is_expected() {
        let state = OAuthState::from("csrf-state".to_owned());
        let url = OAuthApplication::current()
            .authorization_url("https://api.github.com", &state, None)
            .unwrap();
        assert!(url.starts_with("https://github.com/login/oauth/authorize?"));
        let pairs = query(&url);
        assert_eq!(value(&pairs, "state"), Some("csrf-state"));
        assert!(value(&pairs, "client_id").is_some());
        assert_eq!(value(&pairs, "scope"), Some("repo user workflow"));
        assert_eq!(value(&pairs, "login"), None);
        assert_eq!(value(&pairs, "allow_signup"), None);
        assert_eq!(value(&pairs, "prompt"), Some("select_account"));
    }

    #[test]
    fn encodes_the_expected_login_and_disables_signup_for_targeted_authentication() {
        let state = OAuthState::from("csrf-state".to_owned());
        let url = OAuthApplication::current()
            .authorization_url(
                "https://enterprise.example.com/api/v3",
                &state,
                Some("mona+work&scope=admin"),
            )
            .unwrap();
        assert!(url.starts_with("https://enterprise.example.com/login/oauth/authorize?"));
        let pairs = query(&url);
        assert_eq!(value(&pairs, "login"), Some("mona+work&scope=admin"));
        assert_eq!(value(&pairs, "allow_signup"), Some("false"));
        assert_eq!(value(&pairs, "state"), Some("csrf-state"));
        assert_ne!(value(&pairs, "scope"), Some("admin"));
        assert_eq!(value(&pairs, "prompt"), None);
    }

    #[test]
    fn falls_back_to_the_development_application() {
        let application = OAuthApplication::current();
        if option_env!("DESKTOP_OAUTH_CLIENT_SECRET").is_none() {
            assert_eq!(application.client_id(), DEVELOPMENT_CLIENT_ID);
            assert_eq!(application.callback_protocol(), DEVELOPMENT_AUTH_PROTOCOL);
        }
        assert!(!format!("{application:?}").contains(application.client_secret()));
    }

    #[test]
    fn generates_distinct_states() {
        assert_ne!(OAuthState::generate(), OAuthState::generate());
    }
}
