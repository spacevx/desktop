use std::{fmt, time::Duration};

use thiserror::Error;
use ureq::{Agent, RequestBuilder};

pub const USER_AGENT: &str = concat!("GitHubDesktop/", env!("CARGO_PKG_VERSION"), " (Windows)");
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAXIMUM_RESPONSE_SIZE: u64 = 10 * 1024 * 1024;
const FOLLOWED_REDIRECTS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redirects {
    Follow,
    Refuse,
}

#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub redirects: Redirects,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Get,
            url: url.into(),
            headers: Vec::new(),
            body: None,
            redirects: Redirects::Follow,
        }
    }

    pub fn post(url: impl Into<String>, body: String) -> Self {
        Self {
            method: HttpMethod::Post,
            body: Some(body),
            ..Self::get(url)
        }
    }

    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    #[must_use]
    pub const fn redirects(mut self, redirects: Redirects) -> Self {
        self.redirects = redirects;
        self
    }

    pub fn header_value(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }

    pub const fn is_success(&self) -> bool {
        self.status >= 200 && self.status < 300
    }
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpResponse")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

fn find_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum HttpError {
    #[error("the request timed out")]
    Timeout,
    #[error("the request failed: {0}")]
    Network(String),
}

pub trait HttpClient: Send + Sync {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OfflineHttpClient;

impl HttpClient for OfflineHttpClient {
    fn send(&self, _request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        Err(HttpError::Network("the network is unavailable".to_owned()))
    }
}

pub struct UreqClient {
    agent: Agent,
}

impl UreqClient {
    pub fn new() -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .max_redirects_will_error(false)
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Default for UreqClient {
    fn default() -> Self {
        Self::new()
    }
}

const fn redirect_limit(redirects: Redirects) -> u32 {
    match redirects {
        Redirects::Follow => FOLLOWED_REDIRECTS,
        Redirects::Refuse => 0,
    }
}

fn prepared<B>(builder: RequestBuilder<B>, request: &HttpRequest) -> RequestBuilder<B> {
    request
        .headers
        .iter()
        .fold(builder, |builder, (name, value)| {
            builder.header(name.as_str(), value.as_str())
        })
        .config()
        .max_redirects(redirect_limit(request.redirects))
        .build()
}

fn http_error(error: &ureq::Error) -> HttpError {
    if matches!(error, &ureq::Error::Timeout(_)) {
        HttpError::Timeout
    } else {
        HttpError::Network(error.to_string())
    }
}

impl HttpClient for UreqClient {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, HttpError> {
        let response = match request.method {
            HttpMethod::Get => prepared(self.agent.get(&request.url), request).call(),
            HttpMethod::Post => prepared(self.agent.post(&request.url), request)
                .send(request.body.as_deref().unwrap_or_default()),
        };
        let mut response = response.map_err(|error| http_error(&error))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAXIMUM_RESPONSE_SIZE)
            .read_to_vec()
            .map_err(|error| http_error(&error))?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_headers_regardless_of_case() {
        let response = HttpResponse {
            status: 200,
            headers: vec![(
                "X-GitHub-Enterprise-Version".to_owned(),
                "3.12.0".to_owned(),
            )],
            body: Vec::new(),
        };
        assert_eq!(
            response.header("x-github-enterprise-version"),
            Some("3.12.0")
        );
        assert!(response.is_success());
    }

    #[test]
    fn keeps_credentials_out_of_debug_output() {
        let request = HttpRequest::post("https://github.com/login", "secret-body".to_owned())
            .header("Authorization", "Bearer secret-token");
        let text = format!("{request:?}");
        assert!(!text.contains("secret"));
    }
}
