use url::Url;

use super::{
    accounts::AccountStore,
    credential::Credential,
    endpoint::{html_origin, is_dot_com, is_ghe, is_gist},
};

const AUTHENTICATE_HEADER_PREFIX: &str = "wwwauth[";
const GITHUB_REALM: &str = "realm=\"GitHub\"";
const THIRD_PARTY_REALMS: [&str; 3] = [
    "realm=\"GitLab\"",
    "realm=\"Gitea\"",
    "realm=\"Atlassian Bitbucket\"",
];
const SECURE_SCHEME: &str = "https";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EndpointKind {
    Generic,
    DotCom,
    GheCom,
    Enterprise,
}

fn kind_from_authenticate_headers(credential: &Credential) -> Option<EndpointKind> {
    credential
        .iter()
        .filter(|(key, _)| key.starts_with(AUTHENTICATE_HEADER_PREFIX))
        .find_map(|(_, value)| {
            if value.contains(GITHUB_REALM) {
                Some(EndpointKind::Enterprise)
            } else if THIRD_PARTY_REALMS.iter().any(|realm| value.contains(realm)) {
                Some(EndpointKind::Generic)
            } else {
                None
            }
        })
}

pub(crate) async fn endpoint_kind(
    credential: &Credential,
    url: &Url,
    accounts: &dyn AccountStore,
) -> EndpointKind {
    if is_gist(url) {
        return EndpointKind::Generic;
    }
    if is_dot_com(url) {
        return EndpointKind::DotCom;
    }
    if is_ghe(url) {
        return EndpointKind::GheCom;
    }
    if let Some(kind) = kind_from_authenticate_headers(credential) {
        return kind;
    }
    let origin = url.origin();
    let signed_in = accounts.accounts().await;
    let existing = signed_in
        .iter()
        .find(|account| html_origin(&account.endpoint).is_some_and(|html| html == origin));
    if let Some(account) = existing {
        let is_dot_com_account = Url::parse(&account.endpoint).is_ok_and(|url| is_dot_com(&url));
        return if is_dot_com_account {
            EndpointKind::DotCom
        } else {
            EndpointKind::Enterprise
        };
    }
    if url.scheme() != SECURE_SCHEME {
        return EndpointKind::Generic;
    }
    if accounts.is_github_host(url.as_str()).await {
        EndpointKind::Enterprise
    } else {
        EndpointKind::Generic
    }
}
