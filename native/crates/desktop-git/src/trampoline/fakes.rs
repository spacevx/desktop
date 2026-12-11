use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use desktop_models::{AccountIdentity, Repository};

use crate::BoxFuture;

use super::{
    accounts::{AccountStore, CredentialLease, GitAccount, LeaseError, LeasedAccount},
    askpass::SshHostPrompt,
    credential_store::CredentialStore,
    error::TrampolineError,
    prompter::{HostTrust, Prompter, SecretResponse},
    ssh_secrets::{SshSecretKey, SshSecretStore},
};

fn normalized(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

#[derive(Default)]
pub(crate) struct FakeAccounts {
    pub(crate) accounts: Mutex<Vec<GitAccount>>,
    pub(crate) repositories: Mutex<Vec<Repository>>,
    pub(crate) github_hosts: Mutex<Vec<String>>,
    pub(crate) lease_failure: Mutex<Option<LeaseError>>,
    pub(crate) holders: Mutex<Vec<String>>,
    pub(crate) released: Arc<AtomicUsize>,
}

impl AccountStore for FakeAccounts {
    fn accounts(&self) -> BoxFuture<'_, Vec<AccountIdentity>> {
        Box::pin(async move {
            let accounts = self.accounts.lock().unwrap();
            accounts
                .iter()
                .map(|account| AccountIdentity {
                    endpoint: account.endpoint.clone(),
                    login: account.login.clone(),
                })
                .collect()
        })
    }

    fn lease_account_token<'a>(
        &'a self,
        account: &'a AccountIdentity,
        holder: &'a str,
    ) -> BoxFuture<'a, Result<LeasedAccount, LeaseError>> {
        Box::pin(async move {
            if let Some(failure) = self.lease_failure.lock().unwrap().clone() {
                return Err(failure);
            }
            self.holders.lock().unwrap().push(holder.to_owned());
            let accounts = self.accounts.lock().unwrap();
            let found = accounts
                .iter()
                .find(|known| known.endpoint == account.endpoint && known.login == account.login)
                .cloned()
                .ok_or(LeaseError::RequiresSignIn)?;
            let released = Arc::clone(&self.released);
            Ok(LeasedAccount {
                account: found,
                lease: CredentialLease::new(move || {
                    released.fetch_add(1, Ordering::SeqCst);
                }),
            })
        })
    }

    fn repository_at<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, Option<Repository>> {
        Box::pin(async move {
            let repositories = self.repositories.lock().unwrap();
            repositories
                .iter()
                .find(|repository| normalized(repository.path.as_path()) == normalized(path))
                .cloned()
        })
    }

    fn is_github_host<'a>(&'a self, url: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(async move {
            let hosts = self.github_hosts.lock().unwrap();
            hosts.iter().any(|host| url.contains(host.as_str()))
        })
    }
}

#[derive(Default)]
pub(crate) struct FakeCredentials {
    pub(crate) usernames: Mutex<HashMap<String, String>>,
    pub(crate) passwords: Mutex<HashMap<(String, String), String>>,
}

impl FakeCredentials {
    pub(crate) fn insert(&self, endpoint: &str, login: &str, password: &str) {
        self.usernames
            .lock()
            .unwrap()
            .insert(endpoint.to_owned(), login.to_owned());
        self.passwords
            .lock()
            .unwrap()
            .insert((endpoint.to_owned(), login.to_owned()), password.to_owned());
    }
}

impl CredentialStore for FakeCredentials {
    fn generic_username<'a>(&'a self, endpoint: &'a str) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { self.usernames.lock().unwrap().get(endpoint).cloned() })
    }

    fn generic_password<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, TrampolineError>> {
        Box::pin(async move {
            let passwords = self.passwords.lock().unwrap();
            Ok(passwords
                .get(&(endpoint.to_owned(), login.to_owned()))
                .cloned())
        })
    }

    fn store_generic_credential<'a>(
        &'a self,
        credential: &'a GitAccount,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.insert(&credential.endpoint, &credential.login, &credential.token);
            Ok(())
        })
    }

    fn delete_generic_credential<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.usernames.lock().unwrap().remove(endpoint);
            self.passwords
                .lock()
                .unwrap()
                .remove(&(endpoint.to_owned(), login.to_owned()));
            Ok(())
        })
    }
}

#[derive(Default)]
pub(crate) struct FakePrompter {
    pub(crate) repository_accounts: Mutex<VecDeque<Option<AccountIdentity>>>,
    pub(crate) repository_prompts: Mutex<Vec<Repository>>,
    pub(crate) association: Mutex<Option<Repository>>,
    pub(crate) associations: Mutex<Vec<(Repository, String)>>,
    pub(crate) generic_account: Mutex<Option<GitAccount>>,
    pub(crate) generic_prompts: Mutex<Vec<(String, Option<String>)>>,
    pub(crate) host_trust: Mutex<Option<HostTrust>>,
    pub(crate) host_prompts: Mutex<Vec<SshHostPrompt>>,
    pub(crate) secret: Mutex<Option<SecretResponse>>,
    pub(crate) secret_prompts: Mutex<Vec<String>>,
}

impl FakePrompter {
    fn secret_response(&self, subject: &str) -> SecretResponse {
        self.secret_prompts.lock().unwrap().push(subject.to_owned());
        let response = self.secret.lock().unwrap().clone();
        response.unwrap_or(SecretResponse::Cancelled)
    }
}

impl Prompter for FakePrompter {
    fn confirm_ssh_host<'a>(&'a self, host: &'a SshHostPrompt) -> BoxFuture<'a, HostTrust> {
        Box::pin(async move {
            self.host_prompts.lock().unwrap().push(host.clone());
            let trust = *self.host_trust.lock().unwrap();
            trust.unwrap_or(HostTrust::Rejected)
        })
    }

    fn ssh_key_passphrase<'a>(&'a self, key_path: &'a str) -> BoxFuture<'a, SecretResponse> {
        Box::pin(async move { self.secret_response(key_path) })
    }

    fn ssh_user_password<'a>(&'a self, username: &'a str) -> BoxFuture<'a, SecretResponse> {
        Box::pin(async move { self.secret_response(username) })
    }

    fn generic_git_authentication<'a>(
        &'a self,
        endpoint: &'a str,
        username: Option<&'a str>,
    ) -> BoxFuture<'a, Option<GitAccount>> {
        Box::pin(async move {
            self.generic_prompts
                .lock()
                .unwrap()
                .push((endpoint.to_owned(), username.map(str::to_owned)));
            self.generic_account.lock().unwrap().clone()
        })
    }

    fn repository_account<'a>(
        &'a self,
        repository: &'a Repository,
    ) -> BoxFuture<'a, Option<AccountIdentity>> {
        Box::pin(async move {
            self.repository_prompts
                .lock()
                .unwrap()
                .push(repository.clone());
            let next = self.repository_accounts.lock().unwrap().pop_front();
            next.flatten()
        })
    }

    fn associate_repository_with_endpoint<'a>(
        &'a self,
        repository: Repository,
        endpoint: &'a str,
    ) -> BoxFuture<'a, Repository> {
        Box::pin(async move {
            self.associations
                .lock()
                .unwrap()
                .push((repository.clone(), endpoint.to_owned()));
            let association = self.association.lock().unwrap().clone();
            association.unwrap_or(repository)
        })
    }
}

#[derive(Default)]
pub(crate) struct FakeSshSecrets {
    pub(crate) secrets: Mutex<HashMap<SshSecretKey, String>>,
}

impl SshSecretStore for FakeSshSecrets {
    fn get<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { self.secrets.lock().unwrap().get(key).cloned() })
    }

    fn set<'a>(
        &'a self,
        key: &'a SshSecretKey,
        secret: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.secrets
                .lock()
                .unwrap()
                .insert(key.clone(), secret.to_owned());
            Ok(())
        })
    }

    fn delete<'a>(&'a self, key: &'a SshSecretKey) -> BoxFuture<'a, Result<(), TrampolineError>> {
        Box::pin(async move {
            self.secrets.lock().unwrap().remove(key);
            Ok(())
        })
    }
}
