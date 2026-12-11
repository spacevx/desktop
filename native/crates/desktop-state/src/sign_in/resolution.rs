use std::time::{SystemTime, UNIX_EPOCH};

use desktop_github::{
    Account, HttpClient, OAuthApplication, OAuthToken, endpoint_host, exchange_oauth_token,
    fetch_user, html_url,
};

use super::CodeExchange;

pub(super) fn issued_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

pub fn authenticate_with_code(
    http: &dyn HttpClient,
    application: &OAuthApplication,
    exchange: &CodeExchange,
    issued_at: u64,
) -> Result<(Account, OAuthToken), String> {
    let token = exchange_oauth_token(
        http,
        application,
        &html_url(&exchange.endpoint),
        &exchange.code,
        issued_at,
    )
    .map_err(|error| error.to_string())?;
    let fetched = fetch_user(http, &exchange.endpoint, &token.access_token)
        .map_err(|error| error.to_string())?;
    if let Some(expected) = &exchange.expected_login
        && !fetched.account.login.eq_ignore_ascii_case(expected)
    {
        return Err(format!(
            "Please sign in as {expected} on {}. The browser signed in to a different account.",
            endpoint_host(&exchange.endpoint)
        ));
    }
    Ok((fetched.account, token))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use desktop_github::{DOT_COM_API_ENDPOINT, HttpError, HttpRequest, HttpResponse, OAuthState};

    use super::*;

    struct ScriptedClient(Mutex<Vec<String>>);

    impl HttpClient for ScriptedClient {
        fn send(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError> {
            self.0.lock().unwrap().push(request.url.clone());
            let body = if request.url.ends_with("/login/oauth/access_token") {
                r#"{"access_token":"new-token","token_type":"bearer","scope":"repo"}"#
            } else if request.url.ends_with("/user") {
                r#"{"login":"Mona","id":1,"avatar_url":"","name":"Mona Lisa"}"#
            } else {
                "[]"
            };
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: body.as_bytes().to_vec(),
            })
        }
    }

    fn exchange(expected_login: Option<&str>) -> CodeExchange {
        CodeExchange {
            endpoint: DOT_COM_API_ENDPOINT.to_owned(),
            code: "code".to_owned(),
            expected_login: expected_login.map(str::to_owned),
            state: OAuthState::from("csrf".to_owned()),
        }
    }

    #[test]
    fn exchanges_the_code_and_fetches_the_user() {
        let client = ScriptedClient(Mutex::new(Vec::new()));
        let (account, token) = authenticate_with_code(
            &client,
            &OAuthApplication::unregistered(),
            &exchange(None),
            1,
        )
        .unwrap();
        assert_eq!(account.login, "Mona");
        assert_eq!(account.token, "new-token");
        assert_eq!(token.access_token, "new-token");
        assert_eq!(
            client.0.lock().unwrap().first().map(String::as_str),
            Some("https://github.com/login/oauth/access_token")
        );
    }

    #[test]
    fn accepts_the_expected_login_case_insensitively() {
        let client = ScriptedClient(Mutex::new(Vec::new()));
        let result = authenticate_with_code(
            &client,
            &OAuthApplication::unregistered(),
            &exchange(Some("mona")),
            1,
        );
        assert!(result.is_ok());
    }

    #[test]
    fn refuses_a_different_account_than_the_expected_one() {
        let client = ScriptedClient(Mutex::new(Vec::new()));
        let error = authenticate_with_code(
            &client,
            &OAuthApplication::unregistered(),
            &exchange(Some("hubot")),
            1,
        )
        .unwrap_err();
        assert_eq!(
            error,
            "Please sign in as hubot on GitHub.com. The browser signed in to a different account."
        );
    }
}
