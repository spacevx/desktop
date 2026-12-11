use std::fmt;

use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::{
    HttpClient, HttpError, HttpRequest, HttpResponse, OAuthApplication, Redirects, USER_AGENT,
    endpoint::absolute_url,
};

pub const MAXIMUM_SAFE_INTEGER: u64 = (1 << 53) - 1;
const ACCESS_TOKEN_PATH: &str = "login/oauth/access_token";
const MILLISECONDS_PER_SECOND: u64 = 1000;
const RATE_LIMITED_ERRORS: [&str; 2] = ["slow_down", "rate_limit_exceeded"];
const TOO_MANY_REQUESTS: u16 = 429;
const FORBIDDEN: u16 = 403;
const SERVER_ERROR: u16 = 500;

#[derive(Clone, PartialEq, Eq)]
pub struct OAuthToken {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<u64>,
    pub refresh_token_expires_at: Option<u64>,
}

impl OAuthToken {
    pub fn from_access_token(access_token: impl Into<String>) -> Self {
        Self {
            access_token: access_token.into(),
            refresh_token: None,
            expires_at: None,
            refresh_token_expires_at: None,
        }
    }
}

impl fmt::Debug for OAuthToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthToken")
            .field("expires_at", &self.expires_at)
            .field("refresh_token_expires_at", &self.refresh_token_expires_at)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestFailure {
    Network,
    RateLimited,
    Server,
    OtherHttp,
    OtherOAuth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum OAuthTokenError {
    #[error("The OAuth token response is invalid.")]
    InvalidResponse,
    #[error("The OAuth token request timed out.")]
    Timeout,
    #[error("The OAuth token request failed.")]
    Failed(RequestFailure),
}

pub fn is_token(value: &str) -> bool {
    !value.is_empty() && !value.chars().any(char::is_whitespace)
}

fn token_field(object: &Map<String, Value>, key: &str) -> Result<Option<String>, OAuthTokenError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(text)) if is_token(text) => Ok(Some(text.clone())),
        Some(_) => Err(OAuthTokenError::InvalidResponse),
    }
}

fn expiration(
    object: &Map<String, Value>,
    key: &str,
    issued_at: u64,
) -> Result<Option<u64>, OAuthTokenError> {
    let Some(value) = object.get(key) else {
        return Ok(None);
    };
    let seconds = value
        .as_u64()
        .filter(|seconds| *seconds <= MAXIMUM_SAFE_INTEGER)
        .ok_or(OAuthTokenError::InvalidResponse)?;
    seconds
        .checked_mul(MILLISECONDS_PER_SECOND)
        .and_then(|milliseconds| milliseconds.checked_add(issued_at))
        .filter(|expires_at| *expires_at <= MAXIMUM_SAFE_INTEGER)
        .map(Some)
        .ok_or(OAuthTokenError::InvalidResponse)
}

fn has_valid_metadata(object: &Map<String, Value>) -> bool {
    let is_bearer = match object.get("token_type") {
        None => true,
        Some(Value::String(kind)) => kind.eq_ignore_ascii_case("bearer"),
        Some(_) => false,
    };
    let is_scope_valid = object.get("scope").is_none_or(Value::is_string);
    let has_orphan_expiry =
        object.contains_key("refresh_token_expires_in") && !object.contains_key("refresh_token");
    is_bearer && is_scope_valid && !has_orphan_expiry && !object.contains_key("error")
}

pub fn parse_oauth_token(value: &Value, issued_at: u64) -> Result<OAuthToken, OAuthTokenError> {
    let object = value
        .as_object()
        .filter(|object| has_valid_metadata(object))
        .filter(|_| issued_at <= MAXIMUM_SAFE_INTEGER)
        .ok_or(OAuthTokenError::InvalidResponse)?;
    let access_token =
        token_field(object, "access_token")?.ok_or(OAuthTokenError::InvalidResponse)?;
    Ok(OAuthToken {
        access_token,
        refresh_token: token_field(object, "refresh_token")?,
        expires_at: expiration(object, "expires_in", issued_at)?,
        refresh_token_expires_at: expiration(object, "refresh_token_expires_in", issued_at)?,
    })
}

fn is_rate_limited(response: &HttpResponse) -> bool {
    response.status == TOO_MANY_REQUESTS
        || (response.status == FORBIDDEN
            && (response.header("x-ratelimit-remaining") == Some("0")
                || response.header("retry-after").is_some()))
}

fn oauth_error(value: &Value) -> Option<OAuthTokenError> {
    let error = value.as_object()?.get("error")?;
    let is_rate_limited = error
        .as_str()
        .is_some_and(|error| RATE_LIMITED_ERRORS.contains(&error));
    Some(OAuthTokenError::Failed(if is_rate_limited {
        RequestFailure::RateLimited
    } else {
        RequestFailure::OtherOAuth
    }))
}

const fn request_error(error: &HttpError) -> OAuthTokenError {
    match error {
        HttpError::Timeout => OAuthTokenError::Timeout,
        HttpError::Network(_) => OAuthTokenError::Failed(RequestFailure::Network),
    }
}

pub fn exchange_oauth_token(
    client: &dyn HttpClient,
    application: &OAuthApplication,
    html_endpoint: &str,
    code: &str,
    issued_at: u64,
) -> Result<OAuthToken, OAuthTokenError> {
    let url = absolute_url(html_endpoint, ACCESS_TOKEN_PATH)
        .map_err(|_| OAuthTokenError::Failed(RequestFailure::Network))?;
    let body = json!({
        "client_id": application.client_id(),
        "client_secret": application.client_secret(),
        "code": code,
    });
    let request = HttpRequest::post(url, body.to_string())
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("User-Agent", USER_AGENT)
        .redirects(Redirects::Refuse);
    let response = client
        .send(&request)
        .map_err(|error| request_error(&error))?;
    if is_rate_limited(&response) {
        return Err(OAuthTokenError::Failed(RequestFailure::RateLimited));
    }
    if response.status >= SERVER_ERROR {
        return Err(OAuthTokenError::Failed(RequestFailure::Server));
    }
    let Ok(value) = serde_json::from_slice::<Value>(&response.body) else {
        return Err(if response.is_success() {
            OAuthTokenError::InvalidResponse
        } else {
            OAuthTokenError::Failed(RequestFailure::OtherHttp)
        });
    };
    if let Some(error) = oauth_error(&value) {
        return Err(error);
    }
    if !response.is_success() {
        return Err(OAuthTokenError::Failed(RequestFailure::OtherHttp));
    }
    parse_oauth_token(&value, issued_at)
}

#[cfg(test)]
mod tests;
