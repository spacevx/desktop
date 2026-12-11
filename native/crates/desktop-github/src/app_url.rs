use std::fmt;

use url::Url;

use crate::OAuthState;

pub const PROTOCOL_LAUNCHER_ARGUMENT: &str = "--protocol-launcher";
const OAUTH_ACTION: &str = "oauth";

#[derive(Clone, PartialEq, Eq)]
pub enum OAuthCallback {
    Authorized {
        code: String,
        state: OAuthState,
    },
    Failed {
        error: String,
        description: Option<String>,
        state: OAuthState,
    },
}

impl OAuthCallback {
    pub const fn state(&self) -> &OAuthState {
        match self {
            Self::Authorized { state, .. } | Self::Failed { state, .. } => state,
        }
    }
}

impl fmt::Debug for OAuthCallback {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorized { state, .. } => formatter
                .debug_struct("Authorized")
                .field("state", state)
                .finish_non_exhaustive(),
            Self::Failed { error, state, .. } => formatter
                .debug_struct("Failed")
                .field("error", error)
                .field("state", state)
                .finish_non_exhaustive(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppUrlAction {
    OAuth(OAuthCallback),
    Unknown,
}

fn first_value(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
}

pub fn parse_app_url(text: &str) -> AppUrlAction {
    let Ok(url) = Url::parse(text) else {
        return AppUrlAction::Unknown;
    };
    let is_oauth = url
        .host_str()
        .is_some_and(|host| host.eq_ignore_ascii_case(OAUTH_ACTION));
    if !is_oauth {
        return AppUrlAction::Unknown;
    }
    let Some(state) = first_value(&url, "state").map(OAuthState::from) else {
        return AppUrlAction::Unknown;
    };
    if let Some(code) = first_value(&url, "code") {
        return AppUrlAction::OAuth(OAuthCallback::Authorized { code, state });
    }
    match first_value(&url, "error") {
        Some(error) => AppUrlAction::OAuth(OAuthCallback::Failed {
            error,
            description: first_value(&url, "error_description"),
            state,
        }),
        None => AppUrlAction::Unknown,
    }
}

pub fn protocol_launch_url<S: AsRef<str>>(arguments: &[S], protocols: &[&str]) -> Option<String> {
    let is_protocol_launch = arguments
        .iter()
        .any(|argument| argument.as_ref() == PROTOCOL_LAUNCHER_ARGUMENT);
    if !is_protocol_launch {
        return None;
    }
    let found = arguments.iter().map(AsRef::as_ref).find(|argument| {
        let has_prefix = protocols.iter().any(|protocol| {
            argument
                .strip_prefix(protocol)
                .is_some_and(|rest| rest.starts_with("://"))
        });
        has_prefix && Url::parse(argument).is_ok()
    });
    if found.is_none() {
        log::error!("Encountered {PROTOCOL_LAUNCHER_ARGUMENT} without app url");
    }
    found.map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE: &str = "e4cd2dea-1567-46aa-8eb2-c7f56e943187";

    #[test]
    fn returns_unknown_by_default() {
        assert_eq!(parse_app_url(""), AppUrlAction::Unknown);
        assert_eq!(
            parse_app_url("x-github-client://openRepo/https://github.com/desktop/desktop"),
            AppUrlAction::Unknown
        );
    }

    #[test]
    fn returns_the_oauth_code() {
        let url = format!("x-github-client://oauth?code=18142422&state={STATE}");
        assert_eq!(
            parse_app_url(&url),
            AppUrlAction::OAuth(OAuthCallback::Authorized {
                code: "18142422".to_owned(),
                state: OAuthState::from(STATE.to_owned()),
            })
        );
    }

    #[test]
    fn returns_oauth_errors_returned_by_the_server() {
        let url = format!(
            "x-github-desktop-auth://oauth/?error=application_suspended&error_description=Your+application+has+been+suspended&state={STATE}"
        );
        assert_eq!(
            parse_app_url(&url),
            AppUrlAction::OAuth(OAuthCallback::Failed {
                error: "application_suspended".to_owned(),
                description: Some("Your application has been suspended".to_owned()),
                state: OAuthState::from(STATE.to_owned()),
            })
        );
    }

    #[test]
    fn requires_a_state() {
        assert_eq!(
            parse_app_url("x-github-desktop-auth://oauth?code=1"),
            AppUrlAction::Unknown
        );
    }

    #[test]
    fn keeps_the_code_out_of_debug_output() {
        let url = format!("x-github-client://oauth?code=secret&state={STATE}");
        assert!(!format!("{:?}", parse_app_url(&url)).contains("secret"));
    }

    #[test]
    fn finds_the_url_of_a_protocol_launch() {
        let protocols = ["x-github-desktop-dev-auth"];
        let url = format!("x-github-desktop-dev-auth://oauth?code=1&state={STATE}");
        let arguments = [
            "desktop.exe".to_owned(),
            PROTOCOL_LAUNCHER_ARGUMENT.to_owned(),
            url.clone(),
        ];
        assert_eq!(
            protocol_launch_url(&arguments, &protocols),
            Some(url.clone())
        );
        let without_switch = ["desktop.exe".to_owned(), url];
        assert_eq!(protocol_launch_url(&without_switch, &protocols), None);
        let other_protocol = [
            PROTOCOL_LAUNCHER_ARGUMENT,
            "x-github-client://oauth?code=1&state=s",
        ];
        assert_eq!(protocol_launch_url(&other_protocol, &protocols), None);
    }
}
