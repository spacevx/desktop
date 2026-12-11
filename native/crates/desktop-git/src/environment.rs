use std::sync::Arc;

use desktop_models::{Remote, Repository};

use crate::{BoxFuture, EnvironmentMap, Git, env_for_authentication};

const DOT_COM_API_ENDPOINT: &str = "https://api.github.com";
const DOT_COM_URL: &str = "https://github.com";
const API_HOST_PREFIX: &str = "api.";
const SCHEME_SEPARATOR: &str = "://";

pub trait ProxyResolver: Send + Sync {
    fn resolve<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Option<String>>;
}

pub fn html_url_for_endpoint(endpoint: &str) -> String {
    if endpoint == DOT_COM_API_ENDPOINT {
        return DOT_COM_URL.to_owned();
    }
    let Some((scheme, rest)) = endpoint.split_once(SCHEME_SEPARATOR) else {
        return endpoint.to_owned();
    };
    let host = rest.split('/').next().unwrap_or(rest);
    let host = host.strip_prefix(API_HOST_PREFIX).unwrap_or(host);
    format!("{scheme}{SCHEME_SEPARATOR}{host}/")
}

pub fn fallback_url_for_proxy_resolve(
    repository: &Repository,
    current_remote: Option<&Remote>,
) -> String {
    if let Some(github_repository) = &repository.github_repository {
        return html_url_for_endpoint(github_repository.endpoint());
    }
    current_remote.map_or_else(|| DOT_COM_URL.to_owned(), |remote| remote.url.clone())
}

fn protocol(remote_url: &str) -> Option<&'static str> {
    let (scheme, _) = remote_url.split_once(SCHEME_SEPARATOR)?;
    if scheme.eq_ignore_ascii_case("https") {
        Some("https")
    } else if scheme.eq_ignore_ascii_case("http") {
        Some("http")
    } else {
        None
    }
}

pub async fn env_for_proxy(
    remote_url: &str,
    environment: &EnvironmentMap,
    resolver: &dyn ProxyResolver,
) -> Option<(String, String)> {
    let protocol = protocol(remote_url)?;
    if environment.contains("ALL_PROXY") {
        log::info!("proxy url not resolved, ALL_PROXY already set");
        return None;
    }
    let key = format!("{protocol}_proxy");
    if environment.contains(&key) {
        log::info!("proxy url not resolved, {key} already set");
        return None;
    }
    let proxy_url = resolver.resolve(remote_url).await?;
    Some((key, proxy_url))
}

pub async fn env_for_remote_operation(git: &Git, remote_url: &str) -> Vec<(String, String)> {
    let mut variables: Vec<(String, String)> = env_for_authentication()
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    if let Some(resolver) = git.proxy_resolver() {
        let environment = EnvironmentMap::from_process();
        variables.extend(env_for_proxy(remote_url, &environment, resolver.as_ref()).await);
    }
    variables
}

pub(crate) type SharedProxyResolver = Arc<dyn ProxyResolver>;

#[cfg(test)]
mod tests {
    use super::{ProxyResolver, env_for_proxy, env_for_remote_operation, html_url_for_endpoint};
    use crate::{
        BoxFuture, EnvironmentMap,
        test_support::{block_on, git},
    };

    struct FixedResolver(Option<&'static str>);

    impl ProxyResolver for FixedResolver {
        fn resolve<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Option<String>> {
            Box::pin(async move {
                let proxy = self.0?;
                let scheme = url.split(':').next().unwrap_or_default();
                Some(format!("{scheme}://{proxy}"))
            })
        }
    }

    fn resolve(
        url: &str,
        variables: &[(&str, &str)],
        proxy: Option<&'static str>,
    ) -> Option<(String, String)> {
        let mut environment = EnvironmentMap::default();
        for (key, value) in variables {
            environment.set(*key, *value);
        }
        block_on(env_for_proxy(url, &environment, &FixedResolver(proxy)))
    }

    #[test]
    fn sets_the_variable_matching_the_protocol() {
        assert_eq!(
            resolve("https://github.com/", &[], Some("proxy:8888")),
            Some(("https_proxy".to_owned(), "https://proxy:8888".to_owned()))
        );
        assert_eq!(
            resolve("HTTP://github.com/", &[], Some("proxy:8888")),
            Some(("http_proxy".to_owned(), "HTTP://proxy:8888".to_owned()))
        );
    }

    #[test]
    fn sets_nothing_without_a_proxy_or_for_unknown_protocols() {
        assert_eq!(resolve("https://github.com/", &[], None), None);
        assert_eq!(resolve("ftp://github.com/", &[], Some("proxy:8888")), None);
        assert_eq!(
            resolve(
                "git@github.com:desktop/desktop.git",
                &[],
                Some("proxy:8888")
            ),
            None
        );
    }

    #[test]
    fn keeps_existing_proxy_variables() {
        for variables in [
            [("https_proxy", "foo")],
            [("HTTPS_PROXY", "foo")],
            [("ALL_PROXY", "foo")],
            [("all_proxy", "foo")],
        ] {
            assert_eq!(
                resolve("https://github.com/", &variables, Some("proxy:8888")),
                None
            );
        }
        assert_eq!(
            resolve(
                "http://github.com/",
                &[("https_proxy", "foo")],
                Some("proxy:8888")
            ),
            Some(("http_proxy".to_owned(), "http://proxy:8888".to_owned()))
        );
    }

    #[test]
    fn disables_terminal_prompts_for_remote_operations() {
        let variables = block_on(env_for_remote_operation(&git(), "https://github.com/"));
        assert_eq!(
            variables,
            [("GIT_TERMINAL_PROMPT".to_owned(), "0".to_owned())]
        );
    }

    #[test]
    fn derives_the_web_address_of_an_endpoint() {
        assert_eq!(
            html_url_for_endpoint("https://api.github.com"),
            "https://github.com"
        );
        assert_eq!(
            html_url_for_endpoint("https://github.example.com/api/v3"),
            "https://github.example.com/"
        );
        assert_eq!(
            html_url_for_endpoint("https://api.example.ghe.com"),
            "https://example.ghe.com/"
        );
    }
}
