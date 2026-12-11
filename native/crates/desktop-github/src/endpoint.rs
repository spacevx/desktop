use url::Url;

use crate::GitHubError;

pub const DOT_COM_API_ENDPOINT: &str = "https://api.github.com";
pub const DOT_COM_FRIENDLY_NAME: &str = "GitHub.com";
const DOT_COM_HTML_URL: &str = "https://github.com";
const DOT_COM_HOSTS: [&str; 2] = ["api.github.com", "github.com"];
const GHE_DOMAIN_SUFFIX: &str = ".ghe.com";
const API_SUBDOMAIN: &str = "api.";
const ROOT_PATH: &str = "/";

fn parsed(endpoint: &str) -> Option<Url> {
    Url::parse(endpoint).ok()
}

fn hostname(endpoint: &str) -> Option<String> {
    parsed(endpoint)?.host_str().map(str::to_owned)
}

fn host_with_port(url: &Url) -> Option<String> {
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    })
}

pub fn is_dot_com(endpoint: &str) -> bool {
    endpoint == DOT_COM_API_ENDPOINT
        || hostname(endpoint).is_some_and(|host| DOT_COM_HOSTS.contains(&host.as_str()))
}

pub fn is_ghe(endpoint: &str) -> bool {
    hostname(endpoint).is_some_and(|host| host.ends_with(GHE_DOMAIN_SUFFIX))
}

pub fn is_ghes(endpoint: &str) -> bool {
    !is_dot_com(endpoint) && !is_ghe(endpoint)
}

pub fn html_url(endpoint: &str) -> String {
    if endpoint == DOT_COM_API_ENDPOINT {
        return DOT_COM_HTML_URL.to_owned();
    }
    let Some(mut url) = parsed(endpoint) else {
        return endpoint.to_owned();
    };
    if !is_ghe(endpoint) {
        return url.origin().ascii_serialization();
    }
    url.set_path(ROOT_PATH);
    url.set_query(None);
    url.set_fragment(None);
    let stripped = url
        .host_str()
        .and_then(|host| host.strip_prefix(API_SUBDOMAIN))
        .map(str::to_owned);
    if let Some(host) = stripped
        && url.set_host(Some(&host)).is_err()
    {
        log::warn!("cannot remove the api subdomain of {endpoint}");
    }
    url.to_string()
}

pub fn enterprise_api_url(address: &str) -> Result<String, GitHubError> {
    let url = parsed(address).ok_or(GitHubError::InvalidUrl)?;
    let host = host_with_port(&url).ok_or(GitHubError::InvalidUrl)?;
    Ok(if is_ghe(address) {
        format!("https://{API_SUBDOMAIN}{host}/")
    } else {
        format!("https://{host}/api/v3")
    })
}

pub fn migrated_ghe_endpoint(endpoint: &str) -> Option<String> {
    let host = hostname(endpoint)?;
    if !is_ghe(endpoint) || host.starts_with(API_SUBDOMAIN) {
        return None;
    }
    enterprise_api_url(endpoint).ok()
}

pub fn api_endpoint(endpoint: &str) -> Result<String, GitHubError> {
    if is_dot_com(endpoint) {
        Ok(DOT_COM_API_ENDPOINT.to_owned())
    } else {
        enterprise_api_url(endpoint)
    }
}

pub fn friendly_endpoint(endpoint: &str) -> String {
    if endpoint == DOT_COM_API_ENDPOINT {
        return DOT_COM_FRIENDLY_NAME.to_owned();
    }
    hostname(&html_url(endpoint)).unwrap_or_else(|| endpoint.to_owned())
}

pub fn endpoint_host(endpoint: &str) -> String {
    if endpoint == DOT_COM_API_ENDPOINT {
        return DOT_COM_FRIENDLY_NAME.to_owned();
    }
    parsed(&html_url(endpoint))
        .as_ref()
        .and_then(host_with_port)
        .unwrap_or_else(|| endpoint.to_owned())
}

pub fn html_hostname(endpoint: &str) -> Option<String> {
    hostname(&html_url(endpoint))
}

pub(crate) fn absolute_url(endpoint: &str, path: &str) -> Result<String, GitHubError> {
    let relative = path.strip_prefix('/').unwrap_or(path);
    let relative = relative.strip_prefix("api/v3/").unwrap_or(relative);
    let base = if endpoint.ends_with('/') {
        endpoint.to_owned()
    } else {
        format!("{endpoint}/")
    };
    let base = Url::parse(&base).map_err(|_| GitHubError::InvalidUrl)?;
    base.join(relative)
        .map(String::from)
        .map_err(|_| GitHubError::InvalidUrl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_github_com_api_endpoint_to_github_com() {
        assert_eq!(html_url("https://api.github.com"), "https://github.com");
    }

    #[test]
    fn strips_the_api_path_from_github_enterprise_server_endpoints() {
        assert_eq!(
            html_url("https://ghe.example.com/api/v3"),
            "https://ghe.example.com"
        );
        assert_eq!(
            html_url("http://ghe.example.com/api"),
            "http://ghe.example.com"
        );
    }

    #[test]
    fn preserves_non_default_ports_for_github_enterprise_server() {
        assert_eq!(
            html_url("https://ghe.example.com:8443/api/v3"),
            "https://ghe.example.com:8443"
        );
        assert_eq!(
            html_url("http://ghe.example.com:8080/api/v3"),
            "http://ghe.example.com:8080"
        );
    }

    #[test]
    fn omits_default_ports_for_github_enterprise_server() {
        assert_eq!(
            html_url("https://ghe.example.com:443/api/v3"),
            "https://ghe.example.com"
        );
    }

    #[test]
    fn strips_the_api_subdomain_from_ghe_com_endpoints() {
        assert_eq!(
            html_url("https://api.my-company.ghe.com/"),
            "https://my-company.ghe.com/"
        );
        assert_eq!(
            html_url("https://api.my-company.ghe.com:8443/"),
            "https://my-company.ghe.com:8443/"
        );
    }

    #[test]
    fn builds_enterprise_api_urls() {
        assert_eq!(
            enterprise_api_url("https://github.mycompany.com").unwrap(),
            "https://github.mycompany.com/api/v3"
        );
        assert_eq!(
            enterprise_api_url("http://ghe.example.com:8443/").unwrap(),
            "https://ghe.example.com:8443/api/v3"
        );
        assert_eq!(
            enterprise_api_url("https://my-company.ghe.com").unwrap(),
            "https://api.my-company.ghe.com/"
        );
        assert!(enterprise_api_url("not a url").is_err());
    }

    #[test]
    fn migrates_ghe_com_endpoints_to_the_api_subdomain() {
        assert_eq!(
            migrated_ghe_endpoint("https://my-company.ghe.com/api/v3").as_deref(),
            Some("https://api.my-company.ghe.com/")
        );
        assert_eq!(
            migrated_ghe_endpoint("https://api.my-company.ghe.com/"),
            None
        );
        assert_eq!(
            migrated_ghe_endpoint("https://ghe.example.com/api/v3"),
            None
        );
    }

    #[test]
    fn classifies_endpoints() {
        assert!(is_dot_com(DOT_COM_API_ENDPOINT));
        assert!(is_dot_com("https://github.com/"));
        assert!(is_ghe("https://api.my-company.ghe.com/"));
        assert!(is_ghes("https://ghe.example.com/api/v3"));
        assert!(!is_ghes("https://api.my-company.ghe.com/"));
    }

    #[test]
    fn names_the_github_com_api_endpoint_github_com() {
        assert_eq!(friendly_endpoint(DOT_COM_API_ENDPOINT), "GitHub.com");
    }

    #[test]
    fn returns_the_host_of_a_github_enterprise_api_endpoint() {
        assert_eq!(
            friendly_endpoint("https://ghe.example.com/api/v3"),
            "ghe.example.com"
        );
        assert_eq!(
            endpoint_host("https://ghe.example.com:8443/api/v3"),
            "ghe.example.com:8443"
        );
    }

    #[test]
    fn joins_paths_to_endpoints_without_a_trailing_slash() {
        assert_eq!(
            absolute_url("https://ghe.example.com/api/v3", "user").unwrap(),
            "https://ghe.example.com/api/v3/user"
        );
        assert_eq!(
            absolute_url("https://api.github.com", "/user/emails").unwrap(),
            "https://api.github.com/user/emails"
        );
        assert_eq!(
            absolute_url("https://ghe.example.com/api/v3", "api/v3/user").unwrap(),
            "https://ghe.example.com/api/v3/user"
        );
    }
}
