mod account;
mod account_credential;
mod api;
mod app_url;
mod auth_key;
mod endpoint;
mod enterprise_url;
mod error;
mod http;
mod oauth_application;
mod oauth_token;
#[cfg(test)]
mod test_support;

pub use account::{
    Account, AccountEmail, EmailVisibility, account_key, accounts_from_json, accounts_to_json,
    sort_accounts, sort_accounts_for_display,
};
pub use account_credential::{
    UnreadableCredential, deserialize_account_credential, serialize_account_credential,
};
pub use api::{
    FetchedUser, can_access_repository, fetch_avatar, fetch_emails, fetch_user, parse_user,
};
pub use app_url::{
    AppUrlAction, OAuthCallback, PROTOCOL_LAUNCHER_ARGUMENT, parse_app_url, protocol_launch_url,
};
pub use auth_key::{generic_username_key, key_for_account, key_for_endpoint};
pub use endpoint::{
    DOT_COM_API_ENDPOINT, DOT_COM_FRIENDLY_NAME, api_endpoint, endpoint_host, enterprise_api_url,
    friendly_endpoint, html_hostname, html_url, is_dot_com, is_ghe, is_ghes, migrated_ghe_endpoint,
};
pub use enterprise_url::{EnterpriseUrlError, is_dot_com_address, validate_enterprise_url};
pub use error::GitHubError;
pub use http::{
    HttpClient, HttpError, HttpMethod, HttpRequest, HttpResponse, OfflineHttpClient, Redirects,
    USER_AGENT, UreqClient,
};
pub use oauth_application::{
    DEVELOPMENT_AUTH_PROTOCOL, OAUTH_SCOPES, OAuthApplication, OAuthState, RELEASE_AUTH_PROTOCOL,
};
pub use oauth_token::{
    MAXIMUM_SAFE_INTEGER, OAuthToken, OAuthTokenError, RequestFailure, exchange_oauth_token,
    is_token, parse_oauth_token,
};
