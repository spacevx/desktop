use serde_json::Value;

use crate::{
    Account, AccountEmail, GitHubError, HttpClient, HttpRequest, HttpResponse, USER_AGENT,
    account::persistence::parse_emails, endpoint::absolute_url,
};

const API_ACCEPT: &str = "application/vnd.github.v3+json, application/json";
const ENTERPRISE_VERSION_HEADER: &str = "x-github-enterprise-version";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedUser {
    pub account: Account,
    pub enterprise_version: Option<String>,
}

fn api_request(endpoint: &str, token: &str, path: &str) -> Result<HttpRequest, GitHubError> {
    let request = HttpRequest::get(absolute_url(endpoint, path)?)
        .header("Accept", API_ACCEPT)
        .header("Content-Type", "application/json")
        .header("User-Agent", USER_AGENT);
    Ok(if token.is_empty() {
        request
    } else {
        request.header("Authorization", format!("Bearer {token}"))
    })
}

fn successful(response: HttpResponse) -> Result<HttpResponse, GitHubError> {
    if response.is_success() {
        Ok(response)
    } else {
        Err(GitHubError::Status(response.status))
    }
}

fn json(response: &HttpResponse) -> Result<Value, GitHubError> {
    serde_json::from_slice(&response.body).map_err(|_| GitHubError::InvalidResponse)
}

fn get(
    client: &dyn HttpClient,
    endpoint: &str,
    token: &str,
    path: &str,
) -> Result<HttpResponse, GitHubError> {
    successful(client.send(&api_request(endpoint, token, path)?)?)
}

fn string(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

pub fn parse_user(value: &Value, endpoint: &str, token: &str) -> Result<Account, GitHubError> {
    let login = string(value, "login").ok_or(GitHubError::InvalidResponse)?;
    let id = value
        .get("id")
        .and_then(Value::as_i64)
        .ok_or(GitHubError::InvalidResponse)?;
    let name = string(value, "name")
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| login.clone());
    Ok(Account {
        endpoint: endpoint.to_owned(),
        token: token.to_owned(),
        emails: Vec::new(),
        avatar_url: string(value, "avatar_url").unwrap_or_default(),
        id,
        name,
        plan: value.get("plan").and_then(|plan| string(plan, "name")),
        login,
    })
}

pub fn fetch_emails(client: &dyn HttpClient, endpoint: &str, token: &str) -> Vec<AccountEmail> {
    match get(client, endpoint, token, "user/emails").and_then(|response| json(&response)) {
        Ok(value) => parse_emails(&value),
        Err(error) => {
            log::warn!("fetchEmails: failed with endpoint {endpoint}: {error}");
            Vec::new()
        }
    }
}

pub fn fetch_user(
    client: &dyn HttpClient,
    endpoint: &str,
    token: &str,
) -> Result<FetchedUser, GitHubError> {
    let response = get(client, endpoint, token, "user")?;
    let enterprise_version = response
        .header(ENTERPRISE_VERSION_HEADER)
        .map(str::to_owned);
    let mut account = parse_user(&json(&response)?, endpoint, token)?;
    account.emails = fetch_emails(client, endpoint, token);
    Ok(FetchedUser {
        account,
        enterprise_version,
    })
}

pub fn can_access_repository(
    client: &dyn HttpClient,
    account: &Account,
    owner: &str,
    name: &str,
) -> bool {
    let path = format!("repos/{owner}/{name}");
    match get(client, &account.endpoint, &account.token, &path) {
        Ok(_) => true,
        Err(error) => {
            log::debug!(
                "cannot access {owner}/{name} on {}: {error}",
                account.endpoint
            );
            false
        }
    }
}

pub fn fetch_avatar(client: &dyn HttpClient, url: &str) -> Result<Vec<u8>, GitHubError> {
    let request = HttpRequest::get(url).header("User-Agent", USER_AGENT);
    Ok(successful(client.send(&request)?)?.body)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        EmailVisibility, HttpError,
        test_support::{FakeHttpClient, json_response},
    };

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the fake client takes responders that can fail"
    )]
    fn user_and_emails(request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        if request.url.ends_with("/user") {
            let mut response = json_response(
                200,
                &json!({
                    "login": "mona",
                    "id": 42,
                    "avatar_url": "https://avatars.example.com/u/42",
                    "name": null,
                    "plan": { "name": "pro" },
                }),
            );
            response.headers.push((
                "X-GitHub-Enterprise-Version".to_owned(),
                "3.14.0".to_owned(),
            ));
            Ok(response)
        } else {
            Ok(json_response(
                200,
                &json!([{ "email": "mona@example.com", "verified": true, "primary": true, "visibility": "private" }]),
            ))
        }
    }

    #[test]
    fn fetches_the_user_and_their_emails() {
        let client = FakeHttpClient::new(user_and_emails);
        let fetched = fetch_user(&client, "https://ghe.example.com/api/v3", "token").unwrap();
        assert_eq!(fetched.account.login, "mona");
        assert_eq!(fetched.account.name, "mona");
        assert_eq!(fetched.account.id, 42);
        assert_eq!(fetched.account.plan.as_deref(), Some("pro"));
        assert_eq!(fetched.account.token, "token");
        assert_eq!(fetched.enterprise_version.as_deref(), Some("3.14.0"));
        assert_eq!(
            fetched.account.emails.first().map(|email| email.visibility),
            Some(EmailVisibility::Private)
        );
        let urls: Vec<String> = client.requests().into_iter().map(|r| r.url).collect();
        assert_eq!(
            urls,
            [
                "https://ghe.example.com/api/v3/user",
                "https://ghe.example.com/api/v3/user/emails"
            ]
        );
        let first = client.requests().into_iter().next().unwrap();
        assert_eq!(first.header_value("Authorization"), Some("Bearer token"));
    }

    #[test]
    fn keeps_the_user_when_emails_cannot_be_fetched() {
        let client = FakeHttpClient::new(|request| {
            if request.url.ends_with("/emails") {
                Ok(json_response(403, &json!({})))
            } else {
                user_and_emails(request)
            }
        });
        let fetched = fetch_user(&client, "https://api.github.com", "token").unwrap();
        assert_eq!(fetched.account.emails, Vec::new());
    }

    #[test]
    fn reports_a_rejected_token() {
        let client = FakeHttpClient::new(|_| Ok(json_response(401, &json!({}))));
        assert_eq!(
            fetch_user(&client, "https://api.github.com", "token"),
            Err(GitHubError::Status(401))
        );
    }

    #[test]
    fn omits_the_authorization_header_for_anonymous_requests() {
        let client = FakeHttpClient::new(|_| Ok(json_response(200, &json!({}))));
        assert!(can_access_repository(
            &client,
            &Account::anonymous(),
            "desktop",
            "desktop"
        ));
        let request = client.requests().into_iter().next().unwrap();
        assert_eq!(request.url, "https://api.github.com/repos/desktop/desktop");
        assert_eq!(request.header_value("Authorization"), None);
    }
}
