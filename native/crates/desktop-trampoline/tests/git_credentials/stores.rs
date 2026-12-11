use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use desktop_git::{
    AccountStore, BoxFuture, CredentialStore, GitAccount, HostTrust, LeaseError, LeasedAccount,
    Prompter, SecretResponse, SshHostPrompt, SshSecretKey, SshSecretStore, TrampolineError,
};
use desktop_models::{AccountIdentity, Repository};

#[derive(Default)]
pub(super) struct MemoryCredentials {
    pub(super) passwords: Mutex<HashMap<String, (String, String)>>,
}

impl CredentialStore for MemoryCredentials {
    fn generic_username<'a>(&'a self, endpoint: &'a str) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            let passwords = self.passwords.lock().unwrap();
            passwords.get(endpoint).map(|(login, _)| login.clone())
        })
    }

    fn generic_password<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, TrampolineError>> {
        Box::pin(async move {
            let passwords = self.passwords.lock().unwrap();
            let stored = passwords.get(endpoint).filter(|(known, _)| known == login);
            Ok(stored.map(|(_, password)| password.clone()))
        })
    }

    fn store_generic_credential<'a>(
        &'a self,
        credential: &'a GitAccount,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.passwords.lock().unwrap().insert(
                credential.endpoint.clone(),
                (credential.login.clone(), credential.token.clone()),
            );
            Ok(())
        })
    }

    fn delete_generic_credential<'a>(
        &'a self,
        endpoint: &'a str,
        _login: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.passwords.lock().unwrap().remove(endpoint);
            Ok(())
        })
    }
}

pub(super) struct SignedOut;

impl AccountStore for SignedOut {
    fn accounts(&self) -> BoxFuture<'_, Vec<AccountIdentity>> {
        Box::pin(async { Vec::new() })
    }

    fn lease_account_token<'a>(
        &'a self,
        _account: &'a AccountIdentity,
        _holder: &'a str,
    ) -> BoxFuture<'a, Result<LeasedAccount, LeaseError>> {
        Box::pin(async { Err(LeaseError::RequiresSignIn) })
    }

    fn repository_at<'a>(&'a self, _path: &'a Path) -> BoxFuture<'a, Option<Repository>> {
        Box::pin(async { None })
    }

    fn is_github_host<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}

#[derive(Default)]
pub(super) struct CancellingPrompter {
    pub(super) prompts: AtomicUsize,
}

impl Prompter for CancellingPrompter {
    fn confirm_ssh_host<'a>(&'a self, _host: &'a SshHostPrompt) -> BoxFuture<'a, HostTrust> {
        Box::pin(async { HostTrust::Rejected })
    }

    fn ssh_key_passphrase<'a>(&'a self, _key_path: &'a str) -> BoxFuture<'a, SecretResponse> {
        Box::pin(async { SecretResponse::Cancelled })
    }

    fn ssh_user_password<'a>(&'a self, _username: &'a str) -> BoxFuture<'a, SecretResponse> {
        Box::pin(async { SecretResponse::Cancelled })
    }

    fn generic_git_authentication<'a>(
        &'a self,
        _endpoint: &'a str,
        _username: Option<&'a str>,
    ) -> BoxFuture<'a, Option<GitAccount>> {
        Box::pin(async {
            self.prompts.fetch_add(1, Ordering::SeqCst);
            None
        })
    }

    fn repository_account<'a>(
        &'a self,
        _repository: &'a Repository,
    ) -> BoxFuture<'a, Option<AccountIdentity>> {
        Box::pin(async { None })
    }

    fn associate_repository_with_endpoint<'a>(
        &'a self,
        repository: Repository,
        _endpoint: &'a str,
    ) -> BoxFuture<'a, Repository> {
        Box::pin(async { repository })
    }
}

pub(super) struct StoredPassword;

impl SshSecretStore for StoredPassword {
    fn get<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            match key {
                SshSecretKey::UserPassword { username } if username == "git@example.com" => {
                    Some("stored-secret".to_owned())
                }
                SshSecretKey::UserPassword { .. } | SshSecretKey::KeyPassphrase { .. } => None,
            }
        })
    }

    fn set<'a>(
        &'a self,
        _key: &'a SshSecretKey,
        _secret: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async { Ok(()) })
    }

    fn delete<'a>(&'a self, _key: &'a SshSecretKey) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async { Ok(()) })
    }
}
