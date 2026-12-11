use url::{Origin, Url};

const DOT_COM_API_ENDPOINT: &str = "https://api.github.com";
const DOT_COM_HTML_URL: &str = "https://github.com";
const DOT_COM_HOSTS: [&str; 2] = ["api.github.com", "github.com"];
const GIST_HOSTS: [&str; 2] = ["gist.github.com", "gist.ghe.io"];
const GHE_SUFFIX: &str = ".ghe.com";
const API_PREFIX: &str = "api.";

pub fn url_without_credentials(url: &Url) -> String {
    let mut url = url.clone();
    let _cannot_have_username = url.set_username("");
    let _cannot_have_password = url.set_password(None);
    url.into()
}

fn has_host(url: &Url, hosts: &[&str]) -> bool {
    url.host_str().is_some_and(|host| hosts.contains(&host))
}

pub(crate) fn is_dot_com(url: &Url) -> bool {
    has_host(url, &DOT_COM_HOSTS)
}

pub(crate) fn is_gist(url: &Url) -> bool {
    has_host(url, &GIST_HOSTS)
}

pub(crate) fn is_ghe(url: &Url) -> bool {
    url.host_str()
        .is_some_and(|host| host.ends_with(GHE_SUFFIX))
}

fn host_with_port(url: &Url) -> Option<String> {
    let host = url.host_str()?;
    Some(
        url.port()
            .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}")),
    )
}

pub(crate) fn api_endpoint(url: &Url) -> Option<String> {
    if is_dot_com(url) {
        return Some(DOT_COM_API_ENDPOINT.to_owned());
    }
    let host = host_with_port(url)?;
    Some(if is_ghe(url) {
        format!("https://{API_PREFIX}{host}/")
    } else {
        format!("https://{host}/api/v3")
    })
}

pub(crate) fn html_origin(endpoint: &str) -> Option<Origin> {
    if endpoint == DOT_COM_API_ENDPOINT {
        return Some(Url::parse(DOT_COM_HTML_URL).ok()?.origin());
    }
    let mut url = Url::parse(endpoint).ok()?;
    if is_ghe(&url)
        && let Some(host) = url
            .host_str()
            .and_then(|host| host.strip_prefix(API_PREFIX))
    {
        let host = host.to_owned();
        url.set_host(Some(&host)).ok()?;
    }
    Some(url.origin())
}

pub(crate) fn is_same_origin(url: &Url, endpoint: &str) -> bool {
    html_origin(endpoint).is_some_and(|origin| origin.is_tuple() && origin == url.origin())
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::{
        api_endpoint, is_dot_com, is_ghe, is_gist, is_same_origin, url_without_credentials,
    };

    fn url(value: &str) -> Url {
        Url::parse(value).unwrap()
    }

    #[test]
    fn removes_the_username_and_password() {
        assert_eq!(
            url_without_credentials(&url("https://mona:secret@example.com/owner/repo.git")),
            "https://example.com/owner/repo.git"
        );
        assert_eq!(
            url_without_credentials(&url("https://example.com")),
            "https://example.com/"
        );
    }

    #[test]
    fn recognizes_the_github_hosts() {
        assert!(is_dot_com(&url("https://github.com/")));
        assert!(is_dot_com(&url("https://api.github.com")));
        assert!(!is_dot_com(&url("https://gist.github.com/")));
        assert!(is_gist(&url("https://gist.github.com/")));
        assert!(is_ghe(&url("https://octo.ghe.com/")));
        assert!(!is_ghe(&url("https://ghe.com.example.org/")));
    }

    #[test]
    fn derives_the_api_endpoint_of_a_host() {
        assert_eq!(
            api_endpoint(&url("https://github.com/")).unwrap(),
            "https://api.github.com"
        );
        assert_eq!(
            api_endpoint(&url("https://octo.ghe.com/")).unwrap(),
            "https://api.octo.ghe.com/"
        );
        assert_eq!(
            api_endpoint(&url("https://github.example.com:8443/owner/repo")).unwrap(),
            "https://github.example.com:8443/api/v3"
        );
    }

    #[test]
    fn compares_the_scheme_host_and_port_with_the_account_endpoint() {
        let dot_com = "https://api.github.com";
        assert!(is_same_origin(&url("https://github.com/"), dot_com));
        assert!(!is_same_origin(&url("http://github.com/"), dot_com));
        assert!(!is_same_origin(&url("https://github.com:8443/"), dot_com));
        assert!(!is_same_origin(&url("https://api.github.com/"), dot_com));
        assert!(is_same_origin(
            &url("https://octo.ghe.com/owner/repo.git"),
            "https://api.octo.ghe.com/"
        ));
        assert!(is_same_origin(
            &url("https://github.example.com/owner/repo.git"),
            "https://github.example.com/api/v3"
        ));
        assert!(!is_same_origin(&url("https://github.com/"), "not a url"));
    }
}
