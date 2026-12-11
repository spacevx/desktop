use std::sync::Arc;

use desktop_git::{BoxFuture, CredentialStore, GitAccount, TrampolineError};
use desktop_storage::preferences;

use super::vault::SecretVault;
use crate::{StateError, Storage};

pub const GENERIC_USERNAME_KEY_PREFIX: &str = "genericGitAuth/username/";

const ENDPOINT_KEY_APPLICATION: &str = if cfg!(debug_assertions) {
    "GitHub Desktop Dev"
} else {
    "GitHub"
};

pub fn key_for_endpoint(endpoint: &str) -> String {
    format!("{ENDPOINT_KEY_APPLICATION} - {endpoint}")
}

fn username_key(endpoint: &str) -> String {
    format!("{GENERIC_USERNAME_KEY_PREFIX}{endpoint}")
}

fn store_error(error: &StateError) -> TrampolineError {
    TrampolineError::Store(error.to_string())
}

pub struct GenericCredentials {
    storage: Storage,
    vault: Arc<dyn SecretVault>,
}

impl GenericCredentials {
    pub fn new(storage: Storage, vault: Arc<dyn SecretVault>) -> Self {
        Self { storage, vault }
    }

    fn username(&self, endpoint: &str) -> Result<Option<String>, StateError> {
        let key = username_key(endpoint);
        self.storage
            .run(|database| preferences::get_string(database, &key))
    }

    fn store(&self, credential: &GitAccount) -> Result<(), StateError> {
        let key = username_key(&credential.endpoint);
        self.storage
            .run(|database| preferences::set_string(database, &key, &credential.login))?;
        let service = key_for_endpoint(&credential.endpoint);
        self.vault
            .set(&service, &credential.login, &credential.token)
    }

    fn delete(&self, endpoint: &str, login: &str) -> Result<(), StateError> {
        let key = username_key(endpoint);
        self.storage
            .run(|database| preferences::remove(database, &key))?;
        self.vault.delete(&key_for_endpoint(endpoint), login)
    }
}

impl CredentialStore for GenericCredentials {
    fn generic_username<'a>(&'a self, endpoint: &'a str) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            self.username(endpoint).unwrap_or_else(|error| {
                log::error!("Could not read the username for {endpoint}: {error}");
                None
            })
        })
    }

    fn generic_password<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, TrampolineError>> {
        Box::pin(async move {
            self.vault
                .get(&key_for_endpoint(endpoint), login)
                .map_err(|error| store_error(&error))
        })
    }

    fn store_generic_credential<'a>(
        &'a self,
        credential: &'a GitAccount,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move { self.store(credential).map_err(|error| store_error(&error)) })
    }

    fn delete_generic_credential<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.delete(endpoint, login)
                .map_err(|error| store_error(&error))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use desktop_git::{CredentialStore, GitAccount};
    use desktop_storage::Database;
    use futures_lite::future::block_on;

    use super::{GenericCredentials, key_for_endpoint};
    use crate::{Storage, credentials::vault::MemoryVault};

    const ENDPOINT: &str = "https://git.example.com/";

    fn credentials() -> (GenericCredentials, Arc<MemoryVault>) {
        let vault = Arc::new(MemoryVault::default());
        let storage = Storage::new(Database::open_in_memory().unwrap());
        let store = GenericCredentials::new(storage, Arc::<MemoryVault>::clone(&vault));
        (store, vault)
    }

    fn account(login: &str, token: &str) -> GitAccount {
        GitAccount {
            login: login.to_owned(),
            endpoint: ENDPOINT.to_owned(),
            token: token.to_owned(),
        }
    }

    #[test]
    fn names_the_password_entry_after_the_endpoint() {
        assert_eq!(
            key_for_endpoint(ENDPOINT),
            "GitHub Desktop Dev - https://git.example.com/"
        );
    }

    #[test]
    fn remembers_the_username_and_keeps_the_password_in_the_vault() {
        let (store, vault) = credentials();
        assert_eq!(block_on(store.generic_username(ENDPOINT)), None);
        block_on(store.store_generic_credential(&account("mona", "hunter2"))).unwrap();
        assert_eq!(
            block_on(store.generic_username(ENDPOINT)).as_deref(),
            Some("mona")
        );
        assert_eq!(
            block_on(store.generic_password(ENDPOINT, "mona")).unwrap(),
            Some("hunter2".to_owned())
        );
        assert_eq!(
            block_on(store.generic_password(ENDPOINT, "hubot")).unwrap(),
            None
        );
        assert_eq!(
            vault.targets(),
            ["GitHub Desktop Dev - https://git.example.com//mona"]
        );
    }

    #[test]
    fn deletes_both_the_username_and_the_password() {
        let (store, vault) = credentials();
        block_on(store.store_generic_credential(&account("mona", "hunter2"))).unwrap();
        block_on(store.delete_generic_credential(ENDPOINT, "mona")).unwrap();
        assert_eq!(block_on(store.generic_username(ENDPOINT)), None);
        assert_eq!(vault.targets(), Vec::<String>::new());
    }
}
