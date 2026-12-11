use std::{
    collections::BTreeMap,
    sync::{Mutex, PoisonError},
};

use desktop_win::credentials::{
    CredentialError, delete_generic_credential, read_generic_credential, write_generic_credential,
};

use crate::StateError;

pub trait SecretVault: Send + Sync {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, StateError>;

    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), StateError>;

    fn delete(&self, service: &str, account: &str) -> Result<(), StateError>;
}

pub fn vault_target(service: &str, account: &str) -> String {
    format!("{service}/{account}")
}

fn vault_error(error: &CredentialError) -> StateError {
    StateError::Message(error.to_string())
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsCredentialVault;

impl SecretVault for WindowsCredentialVault {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, StateError> {
        let stored = read_generic_credential(&vault_target(service, account))
            .map_err(|error| vault_error(&error))?;
        Ok(stored.map(|credential| String::from_utf8_lossy(&credential.secret).into_owned()))
    }

    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), StateError> {
        write_generic_credential(&vault_target(service, account), account, secret.as_bytes())
            .map_err(|error| vault_error(&error))
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), StateError> {
        delete_generic_credential(&vault_target(service, account))
            .map(drop)
            .map_err(|error| vault_error(&error))
    }
}

#[derive(Debug, Default)]
pub struct MemoryVault {
    secrets: Mutex<BTreeMap<String, String>>,
}

impl MemoryVault {
    pub fn targets(&self) -> Vec<String> {
        let secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        secrets.keys().cloned().collect()
    }
}

impl SecretVault for MemoryVault {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, StateError> {
        let secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(secrets.get(&vault_target(service, account)).cloned())
    }

    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), StateError> {
        let mut secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        secrets.insert(vault_target(service, account), secret.to_owned());
        Ok(())
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), StateError> {
        let mut secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        secrets.remove(&vault_target(service, account));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{MemoryVault, SecretVault, WindowsCredentialVault, vault_target};

    #[test]
    fn names_entries_as_keytar_does() {
        assert_eq!(
            vault_target("GitHub - https://example.com/", "mona"),
            "GitHub - https://example.com//mona"
        );
    }

    #[test]
    fn keeps_secrets_in_memory() {
        let vault = MemoryVault::default();
        vault.set("service", "mona", "hunter2").unwrap();
        assert_eq!(
            vault.get("service", "mona").unwrap().as_deref(),
            Some("hunter2")
        );
        assert_eq!(vault.get("service", "hubot").unwrap(), None);
        vault.delete("service", "mona").unwrap();
        assert_eq!(vault.targets(), Vec::<String>::new());
    }

    #[test]
    fn stores_utf8_secrets_in_the_windows_credential_manager() {
        let service = format!("GitHub Desktop Native Tests - vault {}", std::process::id());
        let vault = WindowsCredentialVault;
        vault.set(&service, "mona", "p\u{e4}ssword").unwrap();
        assert_eq!(
            vault.get(&service, "mona").unwrap().as_deref(),
            Some("p\u{e4}ssword")
        );
        vault.delete(&service, "mona").unwrap();
        assert_eq!(vault.get(&service, "mona").unwrap(), None);
        vault.delete(&service, "mona").unwrap();
    }
}
