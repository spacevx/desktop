use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use desktop_github::{HttpClient, OAuthApplication, OfflineHttpClient, UreqClient};
use desktop_win::credentials::{
    delete_generic_credential, read_generic_credential, write_generic_credential,
};
use gpui_kit::App;

use crate::StateError;

pub trait SecureStore: Send + Sync {
    fn get_item(&self, key: &str, login: &str) -> Result<Option<String>, StateError>;

    fn set_item(&self, key: &str, login: &str, value: &str) -> Result<(), StateError>;

    fn delete_item(&self, key: &str, login: &str) -> Result<(), StateError>;
}

fn target(key: &str, login: &str) -> String {
    format!("{key}/{login}")
}

fn unavailable(error: &impl std::fmt::Display) -> StateError {
    StateError::Message(format!("The secure storage is unavailable: {error}"))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CredentialManager;

impl SecureStore for CredentialManager {
    fn get_item(&self, key: &str, login: &str) -> Result<Option<String>, StateError> {
        let blob = read_generic_credential(&target(key, login)).map_err(|e| unavailable(&e))?;
        blob.map(|credential| {
            String::from_utf8(credential.secret).map_err(|_| {
                StateError::Message("The stored credential cannot be read.".to_owned())
            })
        })
        .transpose()
    }

    fn set_item(&self, key: &str, login: &str, value: &str) -> Result<(), StateError> {
        write_generic_credential(&target(key, login), login, value.as_bytes())
            .map_err(|error| unavailable(&error))
    }

    fn delete_item(&self, key: &str, login: &str) -> Result<(), StateError> {
        delete_generic_credential(&target(key, login))
            .map(|_| ())
            .map_err(|error| unavailable(&error))
    }
}

#[derive(Debug, Default)]
pub struct MemorySecureStore(Mutex<HashMap<String, String>>);

impl MemorySecureStore {
    fn items(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SecureStore for MemorySecureStore {
    fn get_item(&self, key: &str, login: &str) -> Result<Option<String>, StateError> {
        Ok(self.items().get(&target(key, login)).cloned())
    }

    fn set_item(&self, key: &str, login: &str, value: &str) -> Result<(), StateError> {
        self.items().insert(target(key, login), value.to_owned());
        Ok(())
    }

    fn delete_item(&self, key: &str, login: &str) -> Result<(), StateError> {
        self.items().remove(&target(key, login));
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserLauncher {
    System,
    Suppressed,
}

impl BrowserLauncher {
    pub fn open(self, url: &str, cx: &App) {
        match self {
            Self::System => cx.open_url(url),
            Self::Suppressed => log::info!("not opening the browser for {url}"),
        }
    }
}

#[derive(Clone)]
pub struct AccountsEnvironment {
    pub http: Arc<dyn HttpClient>,
    pub secure_store: Arc<dyn SecureStore>,
    pub application: OAuthApplication,
    pub browser: BrowserLauncher,
}

impl AccountsEnvironment {
    pub fn system() -> Self {
        Self {
            http: Arc::new(UreqClient::new()),
            secure_store: Arc::new(CredentialManager),
            application: OAuthApplication::current(),
            browser: BrowserLauncher::System,
        }
    }

    pub fn offline() -> Self {
        Self {
            http: Arc::new(OfflineHttpClient),
            secure_store: Arc::new(MemorySecureStore::default()),
            application: OAuthApplication::current(),
            browser: BrowserLauncher::Suppressed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_items_per_key_and_login() {
        let store = MemorySecureStore::default();
        store
            .set_item("GitHub - endpoint", "mona", "token")
            .unwrap();
        assert_eq!(
            store
                .get_item("GitHub - endpoint", "mona")
                .unwrap()
                .as_deref(),
            Some("token")
        );
        assert_eq!(store.get_item("GitHub - endpoint", "hubot").unwrap(), None);
        store.delete_item("GitHub - endpoint", "mona").unwrap();
        assert_eq!(store.get_item("GitHub - endpoint", "mona").unwrap(), None);
    }

    #[test]
    fn names_credentials_like_keytar() {
        assert_eq!(
            target("GitHub - https://api.github.com", "mona"),
            "GitHub - https://api.github.com/mona"
        );
    }
}
