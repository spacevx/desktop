use std::fmt;

use desktop_models::{AccountIdentity, Repository};

use crate::BoxFuture;

use super::{accounts::GitAccount, askpass::SshHostPrompt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretRetention {
    Remember,
    Forget,
}

#[derive(Clone, PartialEq, Eq)]
pub enum SecretResponse {
    Cancelled,
    Provided {
        secret: String,
        retention: SecretRetention,
    },
}

impl fmt::Debug for SecretResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => formatter.write_str("Cancelled"),
            Self::Provided { retention, .. } => formatter
                .debug_struct("Provided")
                .field("retention", retention)
                .finish_non_exhaustive(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostTrust {
    Trusted,
    Rejected,
}

pub trait Prompter: Send + Sync {
    fn confirm_ssh_host<'a>(&'a self, host: &'a SshHostPrompt) -> BoxFuture<'a, HostTrust>;

    fn ssh_key_passphrase<'a>(&'a self, key_path: &'a str) -> BoxFuture<'a, SecretResponse>;

    fn ssh_user_password<'a>(&'a self, username: &'a str) -> BoxFuture<'a, SecretResponse>;

    fn generic_git_authentication<'a>(
        &'a self,
        endpoint: &'a str,
        username: Option<&'a str>,
    ) -> BoxFuture<'a, Option<GitAccount>>;

    fn repository_account<'a>(
        &'a self,
        repository: &'a Repository,
    ) -> BoxFuture<'a, Option<AccountIdentity>>;

    fn associate_repository_with_endpoint<'a>(
        &'a self,
        repository: Repository,
        endpoint: &'a str,
    ) -> BoxFuture<'a, Repository>;
}
