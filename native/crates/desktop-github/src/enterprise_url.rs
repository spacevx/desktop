use thiserror::Error;
use url::Url;

const HTTPS_SCHEME: &str = "https";
const HTTPS_PREFIX: &str = "https://";
const API_PREFIX: &str = "api.";
const DOT_COM_HOST: &str = "github.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum EnterpriseUrlError {
    #[error(
        "The GitHub Enterprise instance address doesn't appear to be a valid URL. We're expecting something like https://example.ghe.com."
    )]
    InvalidUrl,
    #[error(
        "Unsupported protocol. Only https is supported when authenticating with GitHub Enterprise instances."
    )]
    UnsupportedProtocol,
}

fn with_host(address: &str) -> Option<Url> {
    Url::parse(address)
        .ok()
        .filter(|url| url.host_str().is_some_and(|host| !host.is_empty()))
}

pub fn validate_enterprise_url(address: &str) -> Result<String, EnterpriseUrlError> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return Err(EnterpriseUrlError::InvalidUrl);
    }
    let (address, url) = if let Some(url) = with_host(trimmed) {
        (trimmed.to_owned(), url)
    } else {
        let prefixed = format!("{HTTPS_PREFIX}{trimmed}");
        let url = with_host(&prefixed).ok_or(EnterpriseUrlError::InvalidUrl)?;
        (prefixed, url)
    };
    if url.scheme() != HTTPS_SCHEME {
        return Err(EnterpriseUrlError::UnsupportedProtocol);
    }
    Ok(address)
}

pub fn is_dot_com_address(address: &str) -> bool {
    let rest = address.strip_prefix(HTTPS_PREFIX).unwrap_or(address);
    let rest = rest.strip_prefix(API_PREFIX).unwrap_or(rest);
    rest.strip_prefix(DOT_COM_HOST)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_through_a_valid_url() {
        assert_eq!(
            validate_enterprise_url("https://ghe.io:9000").unwrap(),
            "https://ghe.io:9000"
        );
    }

    #[test]
    fn prepends_https_if_no_protocol_is_provided() {
        assert_eq!(validate_enterprise_url("ghe.io").unwrap(), "https://ghe.io");
    }

    #[test]
    fn rejects_an_invalid_protocol() {
        assert_eq!(
            validate_enterprise_url("ftp://ghe.io"),
            Err(EnterpriseUrlError::UnsupportedProtocol)
        );
        assert_eq!(
            validate_enterprise_url("http://ghe.io"),
            Err(EnterpriseUrlError::UnsupportedProtocol)
        );
    }

    #[test]
    fn rejects_whitespace() {
        assert_eq!(
            validate_enterprise_url("    "),
            Err(EnterpriseUrlError::InvalidUrl)
        );
    }

    #[test]
    fn handles_whitespace_alongside_valid_text() {
        assert_eq!(
            validate_enterprise_url("ghe.io   ").unwrap(),
            "https://ghe.io"
        );
    }

    #[test]
    fn recognizes_github_com_addresses() {
        assert!(is_dot_com_address("github.com"));
        assert!(is_dot_com_address("https://github.com/"));
        assert!(is_dot_com_address("https://api.github.com"));
        assert!(is_dot_com_address("api.github.com/foo"));
        assert!(!is_dot_com_address("github.com.example.com"));
        assert!(!is_dot_com_address("http://github.com"));
        assert!(!is_dot_com_address("https://ghe.example.com"));
    }
}
