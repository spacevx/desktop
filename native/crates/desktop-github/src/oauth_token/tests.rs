use serde_json::{Value, json};

use super::*;
use crate::test_support::{FakeHttpClient, json_response, text_response};

const ISSUED_AT: u64 = 1_700_000_000_000;

fn token_response() -> Value {
    json!({
        "access_token": "new-access-token",
        "refresh_token": "new-refresh-token",
        "expires_in": 28_800,
        "refresh_token_expires_in": 15_897_600,
        "token_type": "bearer",
        "scope": "repo,user,workflow",
    })
}

fn with(field: &str, value: Value) -> Value {
    let mut response = token_response();
    response
        .as_object_mut()
        .unwrap()
        .insert(field.to_owned(), value);
    response
}

fn exchange(client: &FakeHttpClient, endpoint: &str) -> Result<OAuthToken, OAuthTokenError> {
    exchange_oauth_token(
        client,
        &OAuthApplication::unregistered(),
        endpoint,
        "browser-code",
        ISSUED_AT,
    )
}

#[test]
fn parses_rotating_credentials_and_absolute_expiration_times() {
    let token = parse_oauth_token(&token_response(), ISSUED_AT).unwrap();
    assert_eq!(token.access_token, "new-access-token");
    assert_eq!(token.refresh_token.as_deref(), Some("new-refresh-token"));
    assert_eq!(token.expires_at, Some(ISSUED_AT + 28_800_000));
    assert_eq!(
        token.refresh_token_expires_at,
        Some(ISSUED_AT + 15_897_600_000)
    );
}

#[test]
fn accepts_legacy_credentials_without_inventing_metadata() {
    let token = parse_oauth_token(&json!({ "access_token": "legacy-token" }), ISSUED_AT).unwrap();
    assert_eq!(token, OAuthToken::from_access_token("legacy-token"));
}

#[test]
fn keeps_missing_lifetimes_unknown_even_when_a_refresh_token_exists() {
    let token = parse_oauth_token(
        &json!({ "access_token": "access", "refresh_token": "refresh" }),
        ISSUED_AT,
    )
    .unwrap();
    assert_eq!(token.refresh_token.as_deref(), Some("refresh"));
    assert_eq!(token.expires_at, None);
    assert_eq!(token.refresh_token_expires_at, None);
}

#[test]
fn accepts_zero_lifetimes_as_already_expired() {
    let mut response = with("expires_in", json!(0));
    response["refresh_token_expires_in"] = json!(0);
    let token = parse_oauth_token(&response, ISSUED_AT).unwrap();
    assert_eq!(token.expires_at, Some(ISSUED_AT));
    assert_eq!(token.refresh_token_expires_at, Some(ISSUED_AT));
}

#[test]
fn rejects_malformed_credentials_without_exposing_their_contents() {
    let malformed = [
        Value::Null,
        json!([]),
        json!("secret-response"),
        json!({}),
        json!({ "access_token": 123 }),
        json!({ "access_token": "" }),
        json!({ "access_token": " " }),
        json!({ "access_token": "token\nsecret" }),
        with("refresh_token", json!("")),
        with("refresh_token", Value::Null),
        with("refresh_token", json!(123)),
        with("error", json!("secret-error")),
        with("token_type", json!("unknown")),
        with("scope", json!([])),
        json!({ "access_token": "access", "refresh_token_expires_in": 60 }),
    ];
    for value in malformed {
        let error = parse_oauth_token(&value, ISSUED_AT).unwrap_err();
        assert_eq!(error, OAuthTokenError::InvalidResponse);
        assert_eq!(error.to_string(), "The OAuth token response is invalid.");
    }
}

#[test]
fn rejects_invalid_lifetimes() {
    for field in ["expires_in", "refresh_token_expires_in"] {
        for value in [
            Value::Null,
            json!("3600"),
            json!(""),
            json!(false),
            json!(-1),
            json!(1.5),
            json!(MAXIMUM_SAFE_INTEGER),
        ] {
            assert_eq!(
                parse_oauth_token(&with(field, value), ISSUED_AT),
                Err(OAuthTokenError::InvalidResponse)
            );
        }
    }
}

#[test]
fn rejects_overflowing_issuance_timestamps() {
    assert_eq!(
        parse_oauth_token(&token_response(), MAXIMUM_SAFE_INTEGER),
        Err(OAuthTokenError::InvalidResponse)
    );
    assert_eq!(
        parse_oauth_token(&token_response(), MAXIMUM_SAFE_INTEGER + 1),
        Err(OAuthTokenError::InvalidResponse)
    );
}

#[test]
fn exchanges_a_code_at_the_html_endpoint() {
    for endpoint in ["https://github.com", "https://enterprise.example/"] {
        let client = FakeHttpClient::new(|_| Ok(json_response(200, &token_response())));
        let token = exchange(&client, endpoint).unwrap();
        assert_eq!(
            token,
            parse_oauth_token(&token_response(), ISSUED_AT).unwrap()
        );
        let requests = client.requests();
        let [request] = requests.as_slice() else {
            panic!("expected one request");
        };
        assert_eq!(
            request.url,
            format!(
                "{}/login/oauth/access_token",
                endpoint.trim_end_matches('/')
            )
        );
        assert_eq!(request.method, crate::HttpMethod::Post);
        assert_eq!(request.redirects, Redirects::Refuse);
        assert_eq!(request.header_value("Accept"), Some("application/json"));
        assert_eq!(request.header_value("User-Agent"), Some(USER_AGENT));
        let body: Value = serde_json::from_str(request.body.as_deref().unwrap()).unwrap();
        assert_eq!(
            body,
            json!({ "client_id": "", "client_secret": "", "code": "browser-code" })
        );
    }
}

#[test]
fn classifies_request_failures_without_leaking_the_response() {
    let cases = [
        (429, json!({}), Vec::new(), RequestFailure::RateLimited),
        (
            403,
            json!({}),
            vec![("x-ratelimit-remaining", "0")],
            RequestFailure::RateLimited,
        ),
        (
            403,
            json!({}),
            vec![("retry-after", "60")],
            RequestFailure::RateLimited,
        ),
        (
            503,
            json!({ "error": "invalid_grant" }),
            Vec::new(),
            RequestFailure::Server,
        ),
        (401, json!({}), Vec::new(), RequestFailure::OtherHttp),
        (403, json!({}), Vec::new(), RequestFailure::OtherHttp),
        (
            200,
            json!({ "error": "unknown-error", "error_description": "secret-description" }),
            Vec::new(),
            RequestFailure::OtherOAuth,
        ),
        (
            400,
            json!({ "error": "slow_down" }),
            Vec::new(),
            RequestFailure::RateLimited,
        ),
        (
            200,
            json!({ "error": "rate_limit_exceeded" }),
            Vec::new(),
            RequestFailure::RateLimited,
        ),
    ];
    for (status, body, headers, failure) in cases {
        assert_request_failure(status, body, &headers, failure);
    }
}

fn assert_request_failure(
    status: u16,
    body: serde_json::Value,
    headers: &[(&str, &str)],
    failure: RequestFailure,
) {
    let headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    let client = FakeHttpClient::new(move |_| {
        let mut response = json_response(status, &body);
        response.headers.clone_from(&headers);
        Ok(response)
    });
    let error = exchange(&client, "https://github.com").unwrap_err();
    assert_eq!(error, OAuthTokenError::Failed(failure));
    assert_eq!(error.to_string(), "The OAuth token request failed.");
    assert!(!format!("{error:?}").contains("secret"));
}

#[test]
fn treats_non_json_failures_as_request_failures() {
    for (status, failure) in [
        (400, RequestFailure::OtherHttp),
        (401, RequestFailure::OtherHttp),
        (429, RequestFailure::RateLimited),
        (500, RequestFailure::Server),
        (502, RequestFailure::Server),
        (503, RequestFailure::Server),
    ] {
        let client = FakeHttpClient::new(move |_| {
            Ok(text_response(
                status,
                "<html>secret-gateway-response</html>",
            ))
        });
        assert_eq!(
            exchange(&client, "https://github.com"),
            Err(OAuthTokenError::Failed(failure))
        );
        assert_eq!(client.requests().len(), 1);
    }
}

#[test]
fn rejects_non_success_statuses_without_trusting_token_fields() {
    let client = FakeHttpClient::new(|_| Ok(json_response(500, &token_response())));
    assert_eq!(
        exchange(&client, "https://github.com"),
        Err(OAuthTokenError::Failed(RequestFailure::Server))
    );
    let client = FakeHttpClient::new(|_| Ok(json_response(404, &token_response())));
    assert_eq!(
        exchange(&client, "https://github.com"),
        Err(OAuthTokenError::Failed(RequestFailure::OtherHttp))
    );
}

#[test]
fn rejects_other_oauth_errors_even_with_valid_token_fields() {
    let client =
        FakeHttpClient::new(|_| Ok(json_response(200, &with("error", json!("secret-error")))));
    assert_eq!(
        exchange(&client, "https://github.com"),
        Err(OAuthTokenError::Failed(RequestFailure::OtherOAuth))
    );
}

#[test]
fn sanitizes_malformed_json_responses() {
    let client = FakeHttpClient::new(|_| Ok(text_response(200, "secret-response-body")));
    assert_eq!(
        exchange(&client, "https://github.com"),
        Err(OAuthTokenError::InvalidResponse)
    );
}

#[test]
fn sanitizes_network_failures_without_retrying() {
    let client = FakeHttpClient::new(|_| Err(HttpError::Network("secret".to_owned())));
    assert_eq!(
        exchange(&client, "https://github.com"),
        Err(OAuthTokenError::Failed(RequestFailure::Network))
    );
    assert_eq!(client.requests().len(), 1);
    let client = FakeHttpClient::new(|_| Err(HttpError::Timeout));
    let error = exchange(&client, "https://github.com").unwrap_err();
    assert_eq!(error, OAuthTokenError::Timeout);
    assert_eq!(error.to_string(), "The OAuth token request timed out.");
}
