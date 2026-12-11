use desktop_github::{
    Account, OAuthToken, accounts_from_json, accounts_to_json, deserialize_account_credential,
    key_for_account, migrated_ghe_endpoint, serialize_account_credential, sort_accounts,
};
use desktop_storage::preferences;

use super::SecureStore;
use crate::{StateError, Storage};

const USERS_KEY: &str = "users";
const ENDPOINT_VERSION_PREFIX: &str = "endpoint-version:";

#[derive(Debug, Default)]
pub(crate) struct LoadedAccounts {
    pub(crate) accounts: Vec<Account>,
    pub(crate) is_save_needed: bool,
    pub(crate) failures: Vec<StateError>,
}

pub(crate) fn migrate_ghe_accounts(accounts: Vec<Account>) -> (Vec<Account>, bool) {
    let mut is_migrated = false;
    let migrated = accounts
        .into_iter()
        .map(|account| match migrated_ghe_endpoint(&account.endpoint) {
            Some(endpoint) => {
                is_migrated = true;
                Account {
                    endpoint,
                    ..account
                }
            }
            None => account,
        })
        .collect();
    (migrated, is_migrated)
}

pub(crate) fn with_account(accounts: &[Account], account: Account) -> Vec<Account> {
    let key = account.key();
    let mut updated = accounts.to_vec();
    if let Some(slot) = updated.iter_mut().find(|existing| existing.key() == key) {
        *slot = account;
        return updated;
    }
    updated.push(account);
    sort_accounts(updated)
}

pub(crate) fn without_account(accounts: &[Account], account: &Account) -> Vec<Account> {
    let key = account.key();
    accounts
        .iter()
        .filter(|existing| existing.key() != key)
        .cloned()
        .collect()
}

fn read_users(storage: &Storage) -> Result<Vec<Account>, StateError> {
    let raw = storage.run(|database| preferences::get_string(database, USERS_KEY))?;
    match raw.filter(|raw| !raw.is_empty()) {
        Some(raw) => accounts_from_json(&raw)
            .map_err(|_| StateError::Message("The saved accounts cannot be read.".to_owned())),
        None => Ok(Vec::new()),
    }
}

fn restore_token(
    account: Account,
    secure_store: &dyn SecureStore,
    loaded: &mut LoadedAccounts,
) -> Option<Account> {
    let key = key_for_account(&account);
    let stored = match secure_store.get_item(&key, &account.login) {
        Ok(stored) => stored,
        Err(error) => {
            log::error!("Error getting token for '{key}'. Skipping.");
            loaded.failures.push(error);
            return None;
        }
    };
    if let Ok(credential) = deserialize_account_credential(stored.as_deref()) {
        let token = credential.map_or_else(String::new, |token| token.access_token);
        return Some(account.with_token(token));
    }
    loaded.is_save_needed = true;
    if let Err(error) = secure_store.delete_item(&key, &account.login) {
        log::error!("Unable to remove unusable GitHub credentials.");
        loaded.failures.push(error);
    }
    None
}

pub(crate) fn load_accounts(
    storage: &Storage,
    secure_store: &dyn SecureStore,
) -> Result<LoadedAccounts, StateError> {
    let (users, is_migrated) = migrate_ghe_accounts(read_users(storage)?);
    let mut loaded = LoadedAccounts {
        is_save_needed: is_migrated,
        ..LoadedAccounts::default()
    };
    let mut accounts: Vec<Account> = Vec::new();
    for user in users {
        if let Some(account) = restore_token(user, secure_store, &mut loaded) {
            accounts = with_account(&accounts, account);
        }
    }
    loaded.accounts = sort_accounts(accounts);
    Ok(loaded)
}

pub(crate) fn save_accounts(storage: &Storage, accounts: &[Account]) -> Result<(), StateError> {
    let text = accounts_to_json(accounts);
    storage.run(|database| preferences::set_string(database, USERS_KEY, &text))
}

pub(crate) fn store_token(
    secure_store: &dyn SecureStore,
    account: &Account,
    token: &OAuthToken,
) -> Result<(), StateError> {
    secure_store.set_item(
        &key_for_account(account),
        &account.login,
        &serialize_account_credential(Some(token)),
    )
}

pub(crate) fn delete_token(
    secure_store: &dyn SecureStore,
    account: &Account,
) -> Result<(), StateError> {
    secure_store.delete_item(&key_for_account(account), &account.login)
}

pub(crate) fn save_endpoint_version(
    storage: &Storage,
    endpoint: &str,
    version: &str,
) -> Result<(), StateError> {
    let key = format!("{ENDPOINT_VERSION_PREFIX}{endpoint}");
    storage.run(|database| preferences::set_string(database, &key, version))
}

#[cfg(test)]
mod tests;
