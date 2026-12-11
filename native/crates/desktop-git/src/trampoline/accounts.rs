use std::{fmt, path::Path};

use desktop_models::{AccountIdentity, Repository};
use thiserror::Error;

use crate::BoxFuture;

#[derive(Clone, PartialEq, Eq)]
pub struct GitAccount {
    pub login: String,
    pub endpoint: String,
    pub token: String,
}

impl fmt::Debug for GitAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GitAccount")
            .field("login", &self.login)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

pub struct CredentialLease(Option<Box<dyn FnOnce() + Send>>);

impl CredentialLease {
    pub fn new(release: impl FnOnce() + Send + 'static) -> Self {
        Self(Some(Box::new(release)))
    }

    pub const fn unmanaged() -> Self {
        Self(None)
    }
}

impl Drop for CredentialLease {
    fn drop(&mut self) {
        if let Some(release) = self.0.take() {
            release();
        }
    }
}

impl fmt::Debug for CredentialLease {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CredentialLease")
    }
}

#[derive(Debug)]
pub struct LeasedAccount {
    pub account: GitAccount,
    pub lease: CredentialLease,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LeaseError {
    #[error("the account must sign in again")]
    RequiresSignIn,
    #[error("could not lease the account token: {0}")]
    Unavailable(String),
}

pub fn is_same_account(first: &AccountIdentity, second: &AccountIdentity) -> bool {
    first.endpoint.to_lowercase() == second.endpoint.to_lowercase()
        && first.login.to_lowercase() == second.login.to_lowercase()
}

pub trait AccountStore: Send + Sync {
    fn accounts(&self) -> BoxFuture<'_, Vec<AccountIdentity>>;

    fn lease_account_token<'a>(
        &'a self,
        account: &'a AccountIdentity,
        holder: &'a str,
    ) -> BoxFuture<'a, Result<LeasedAccount, LeaseError>>;

    fn repository_at<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, Option<Repository>>;

    fn is_github_host<'a>(&'a self, url: &'a str) -> BoxFuture<'a, bool>;
}
