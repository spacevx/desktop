use std::{
    path::{Component, Path},
    sync::{Arc, PoisonError, RwLock},
};

use desktop_git::{
    AccountStore, BoxFuture, CredentialLease, GitAccount, LeaseError, LeasedAccount,
};
use desktop_models::{AccountIdentity, Repository};

pub trait AccountCredentials: Send + Sync {
    fn accounts(&self) -> Vec<AccountIdentity>;

    fn credential_for<'a>(
        &'a self,
        account: &'a AccountIdentity,
    ) -> BoxFuture<'a, Result<GitAccount, LeaseError>>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SignedOutAccounts;

impl AccountCredentials for SignedOutAccounts {
    fn accounts(&self) -> Vec<AccountIdentity> {
        Vec::new()
    }

    fn credential_for<'a>(
        &'a self,
        _account: &'a AccountIdentity,
    ) -> BoxFuture<'a, Result<GitAccount, LeaseError>> {
        Box::pin(async { Err(LeaseError::RequiresSignIn) })
    }
}

#[derive(Clone)]
pub struct AccountsSlot(Arc<RwLock<Arc<dyn AccountCredentials>>>);

impl Default for AccountsSlot {
    fn default() -> Self {
        Self(Arc::new(RwLock::new(Arc::new(SignedOutAccounts))))
    }
}

impl AccountsSlot {
    pub fn install(&self, accounts: Arc<dyn AccountCredentials>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = accounts;
    }

    pub fn current(&self) -> Arc<dyn AccountCredentials> {
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
}

fn normalized(path: &Path) -> String {
    let mut normalized = String::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                normalized.push_str(&prefix.as_os_str().to_string_lossy());
            }
            Component::RootDir => normalized.push('\\'),
            Component::CurDir => {}
            Component::ParentDir => normalized.push_str("..\\"),
            Component::Normal(part) => {
                normalized.push_str(&part.to_string_lossy());
                normalized.push('\\');
            }
        }
    }
    normalized.to_lowercase()
}

#[derive(Clone, Default)]
pub struct KnownRepositories(Arc<RwLock<Vec<Repository>>>);

impl KnownRepositories {
    pub fn replace(&self, repositories: &[Repository]) {
        let mut known = self.0.write().unwrap_or_else(PoisonError::into_inner);
        if known.as_slice() != repositories {
            *known = repositories.to_vec();
        }
    }

    pub fn at(&self, path: &Path) -> Option<Repository> {
        let needle = normalized(path);
        let known = self.0.read().unwrap_or_else(PoisonError::into_inner);
        known
            .iter()
            .find(|repository| normalized(repository.path.as_path()) == needle)
            .cloned()
    }
}

pub struct TrampolineAccounts {
    accounts: AccountsSlot,
    repositories: KnownRepositories,
}

impl TrampolineAccounts {
    pub fn new(accounts: AccountsSlot, repositories: KnownRepositories) -> Self {
        Self {
            accounts,
            repositories,
        }
    }
}

impl AccountStore for TrampolineAccounts {
    fn accounts(&self) -> BoxFuture<'_, Vec<AccountIdentity>> {
        Box::pin(async move { self.accounts.current().accounts() })
    }

    fn lease_account_token<'a>(
        &'a self,
        account: &'a AccountIdentity,
        _holder: &'a str,
    ) -> BoxFuture<'a, Result<LeasedAccount, LeaseError>> {
        Box::pin(async move {
            let accounts = self.accounts.current();
            let account = accounts.credential_for(account).await?;
            Ok(LeasedAccount {
                account,
                lease: CredentialLease::unmanaged(),
            })
        })
    }

    fn repository_at<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, Option<Repository>> {
        Box::pin(async move { self.repositories.at(path) })
    }

    fn is_github_host<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}

#[cfg(test)]
mod tests {
    use std::{path::Path, sync::Arc};

    use desktop_git::{AccountStore, BoxFuture, GitAccount, LeaseError};
    use desktop_models::{AccountIdentity, Repository, RepositoryPath};
    use futures_lite::future::block_on;

    use super::{AccountCredentials, AccountsSlot, KnownRepositories, TrampolineAccounts};

    struct OneAccount;

    fn mona() -> AccountIdentity {
        AccountIdentity {
            endpoint: "https://api.github.com".to_owned(),
            login: "mona".to_owned(),
        }
    }

    impl AccountCredentials for OneAccount {
        fn accounts(&self) -> Vec<AccountIdentity> {
            vec![mona()]
        }

        fn credential_for<'a>(
            &'a self,
            account: &'a AccountIdentity,
        ) -> BoxFuture<'a, Result<GitAccount, LeaseError>> {
            Box::pin(async move {
                Ok(GitAccount {
                    login: account.login.clone(),
                    endpoint: account.endpoint.clone(),
                    token: "token".to_owned(),
                })
            })
        }
    }

    fn repository(path: &str) -> Repository {
        Repository::new(RepositoryPath::new(path).unwrap(), 1)
    }

    #[test]
    fn has_no_account_until_one_is_installed() {
        let slot = AccountsSlot::default();
        let store = TrampolineAccounts::new(slot.clone(), KnownRepositories::default());
        assert_eq!(block_on(store.accounts()), Vec::new());
        assert_eq!(
            block_on(store.lease_account_token(&mona(), "token")).unwrap_err(),
            LeaseError::RequiresSignIn
        );
        slot.install(Arc::new(OneAccount));
        assert_eq!(block_on(store.accounts()), [mona()]);
        let leased = block_on(store.lease_account_token(&mona(), "token")).unwrap();
        assert_eq!(leased.account.token, "token");
        assert!(!block_on(
            store.is_github_host("https://github.example.com/")
        ));
    }

    #[test]
    fn matches_repositories_by_path_regardless_of_case_and_separators() {
        let repositories = KnownRepositories::default();
        repositories.replace(&[repository(r"C:\Users\Mona\Desktop")]);
        let store = TrampolineAccounts::new(AccountsSlot::default(), repositories.clone());
        let found = block_on(store.repository_at(Path::new("c:/users/mona/desktop/")));
        assert_eq!(found.map(|repository| repository.id), Some(1));
        assert_eq!(
            block_on(store.repository_at(Path::new(r"C:\Users\Mona\Other"))),
            None
        );
        repositories.replace(&[]);
        assert_eq!(
            block_on(store.repository_at(Path::new(r"C:\Users\Mona\Desktop"))),
            None
        );
    }
}
