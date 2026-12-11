use crate::BoxFuture;

use super::error::TrampolineError;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SshSecretKey {
    KeyPassphrase { key_path: String },
    UserPassword { username: String },
}

impl SshSecretKey {
    pub const fn description(&self) -> &'static str {
        match self {
            Self::KeyPassphrase { .. } => "SSH key passphrase",
            Self::UserPassword { .. } => "SSH user password",
        }
    }
}

pub trait SshSecretStore: Send + Sync {
    fn get<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Option<String>>;

    fn set<'a>(
        &'a self,
        key: &'a SshSecretKey,
        secret: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>>;

    fn delete<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Result<(), TrampolineError>>;
}
