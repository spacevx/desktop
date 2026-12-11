use std::sync::{Arc, PoisonError, RwLock};

use desktop_git::{BoxFuture, GitAccount, LeaseError};
use desktop_github::Account;
use desktop_models::AccountIdentity;
use gpui_kit::{App, Entity};

use super::AccountsStore;
use crate::{Credentials, credentials::AccountCredentials};

#[derive(Clone, Default)]
pub struct SignedInAccounts(Arc<RwLock<Vec<Account>>>);

impl SignedInAccounts {
    pub fn replace(&self, accounts: &[Account]) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = accounts.to_vec();
    }

    fn find(&self, identity: &AccountIdentity) -> Option<GitAccount> {
        let accounts = self.0.read().unwrap_or_else(PoisonError::into_inner);
        accounts
            .iter()
            .find(|account| {
                account.endpoint.eq_ignore_ascii_case(&identity.endpoint)
                    && account.login.eq_ignore_ascii_case(&identity.login)
            })
            .map(|account| GitAccount {
                login: account.login.clone(),
                endpoint: account.endpoint.clone(),
                token: account.token.clone(),
            })
    }
}

impl AccountCredentials for SignedInAccounts {
    fn accounts(&self) -> Vec<AccountIdentity> {
        let accounts = self.0.read().unwrap_or_else(PoisonError::into_inner);
        accounts
            .iter()
            .filter(|account| !account.token.is_empty())
            .map(|account| AccountIdentity {
                endpoint: account.endpoint.clone(),
                login: account.login.clone(),
            })
            .collect()
    }

    fn credential_for<'a>(
        &'a self,
        account: &'a AccountIdentity,
    ) -> BoxFuture<'a, Result<GitAccount, LeaseError>> {
        Box::pin(async move { self.find(account).ok_or(LeaseError::RequiresSignIn) })
    }
}

pub fn share_accounts_with_git(store: &Entity<AccountsStore>, cx: &mut App) {
    let Some(credentials) = Credentials::try_global(cx) else {
        return;
    };
    let shared = SignedInAccounts::default();
    shared.replace(store.read(cx).accounts());
    credentials.install_accounts(Arc::new(shared.clone()));
    cx.observe(store, move |store, cx| {
        shared.replace(store.read(cx).accounts());
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use desktop_git::LeaseError;
    use desktop_github::Account;
    use desktop_models::AccountIdentity;
    use futures_lite::future::block_on;

    use super::SignedInAccounts;
    use crate::credentials::AccountCredentials;

    fn account(login: &str, token: &str) -> Account {
        Account {
            login: login.to_owned(),
            endpoint: "https://api.github.com".to_owned(),
            token: token.to_owned(),
            emails: Vec::new(),
            avatar_url: String::new(),
            id: 1,
            name: String::new(),
            plan: None,
        }
    }

    fn identity(login: &str) -> AccountIdentity {
        AccountIdentity {
            endpoint: "https://API.github.com".to_owned(),
            login: login.to_owned(),
        }
    }

    #[test]
    fn hands_the_token_of_a_signed_in_account_to_git() {
        let shared = SignedInAccounts::default();
        shared.replace(&[account("mona", "secret"), account("hubot", "")]);
        assert_eq!(shared.accounts().len(), 1);
        let found = block_on(shared.credential_for(&identity("Mona"))).unwrap();
        assert_eq!(found.token, "secret");
        assert_eq!(
            block_on(shared.credential_for(&identity("octocat"))).unwrap_err(),
            LeaseError::RequiresSignIn
        );
    }
}
