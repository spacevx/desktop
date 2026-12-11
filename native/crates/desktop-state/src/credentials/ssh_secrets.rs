use std::{fmt::Write, path::Path, sync::Arc};

use desktop_git::{BoxFuture, SshSecretKey, SshSecretStore, TrampolineError};
use sha2::{Digest, Sha256};

use super::vault::SecretVault;

const SSH_KEY_APPLICATION: &str = if cfg!(debug_assertions) {
    "GitHub Desktop Dev"
} else {
    "GitHub Desktop"
};
const KEY_PASSPHRASES: &str = "SSH key passphrases";
const USER_PASSWORD: &str = "SSH user password";

pub fn ssh_secret_service(key: &SshSecretKey) -> String {
    let name = match key {
        SshSecretKey::KeyPassphrase { .. } => KEY_PASSPHRASES,
        SshSecretKey::UserPassword { .. } => USER_PASSWORD,
    };
    format!("{SSH_KEY_APPLICATION} - {name}")
}

pub async fn file_sha256(path: &Path) -> std::io::Result<String> {
    let contents = async_fs::read(path).await?;
    let digest = Sha256::digest(&contents);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _infallible = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

async fn account(key: &SshSecretKey) -> Result<String, TrampolineError> {
    match key {
        SshSecretKey::KeyPassphrase { key_path } => {
            file_sha256(Path::new(key_path))
                .await
                .map_err(|source| TrampolineError::Io {
                    context: "hashing the SSH key",
                    source,
                })
        }
        SshSecretKey::UserPassword { username } => Ok(username.clone()),
    }
}

pub struct StoredSshSecrets {
    vault: Arc<dyn SecretVault>,
}

impl StoredSshSecrets {
    pub fn new(vault: Arc<dyn SecretVault>) -> Self {
        Self { vault }
    }

    async fn read(&self, key: &SshSecretKey) -> Result<Option<String>, TrampolineError> {
        let account = account(key).await?;
        self.vault
            .get(&ssh_secret_service(key), &account)
            .map_err(|error| TrampolineError::Store(error.to_string()))
    }
}

impl SshSecretStore for StoredSshSecrets {
    fn get<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            self.read(key).await.unwrap_or_else(|error| {
                log::error!("Could not retrieve the {}: {error}", key.description());
                None
            })
        })
    }

    fn set<'a>(
        &'a self,
        key: &'a SshSecretKey,
        secret: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            let account = account(key).await?;
            self.vault
                .set(&ssh_secret_service(key), &account, secret)
                .map_err(|error| TrampolineError::Store(error.to_string()))
        })
    }

    fn delete<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            let account = account(key).await?;
            self.vault
                .delete(&ssh_secret_service(key), &account)
                .map_err(|error| TrampolineError::Store(error.to_string()))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use desktop_git::{SshSecretKey, SshSecretStore};
    use futures_lite::future::block_on;

    use super::{StoredSshSecrets, file_sha256, ssh_secret_service};
    use crate::credentials::vault::MemoryVault;

    const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn hashes_files_as_desktop_does() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("id_ed25519");
        fs::write(&path, "").unwrap();
        assert_eq!(block_on(file_sha256(&path)).unwrap(), EMPTY_SHA256);
    }

    #[test]
    fn stores_key_passphrases_under_the_hash_of_the_key() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("id_ed25519");
        fs::write(&path, "").unwrap();
        let vault = Arc::new(MemoryVault::default());
        let secrets = StoredSshSecrets::new(Arc::<MemoryVault>::clone(&vault));
        let key = SshSecretKey::KeyPassphrase {
            key_path: path.to_string_lossy().into_owned(),
        };
        block_on(secrets.set(&key, "passphrase")).unwrap();
        assert_eq!(
            vault.targets(),
            [format!(
                "GitHub Desktop Dev - SSH key passphrases/{EMPTY_SHA256}"
            )]
        );
        assert_eq!(block_on(secrets.get(&key)).as_deref(), Some("passphrase"));
        block_on(secrets.delete(&key)).unwrap();
        assert_eq!(block_on(secrets.get(&key)), None);
    }

    #[test]
    fn stores_user_passwords_under_the_user_name() {
        let vault = Arc::new(MemoryVault::default());
        let secrets = StoredSshSecrets::new(Arc::<MemoryVault>::clone(&vault));
        let key = SshSecretKey::UserPassword {
            username: "git@example.com".to_owned(),
        };
        assert_eq!(
            ssh_secret_service(&key),
            "GitHub Desktop Dev - SSH user password"
        );
        block_on(secrets.set(&key, "hunter2")).unwrap();
        assert_eq!(block_on(secrets.get(&key)).as_deref(), Some("hunter2"));
    }

    #[test]
    fn finds_nothing_for_a_key_that_cannot_be_read() {
        let secrets = StoredSshSecrets::new(Arc::new(MemoryVault::default()));
        let key = SshSecretKey::KeyPassphrase {
            key_path: "C:/does/not/exist/id_rsa".to_owned(),
        };
        assert_eq!(block_on(secrets.get(&key)), None);
        assert!(block_on(secrets.set(&key, "secret")).is_err());
    }
}
