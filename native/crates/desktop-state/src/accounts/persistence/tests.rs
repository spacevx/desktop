use desktop_github::{DOT_COM_API_ENDPOINT, key_for_endpoint};
use desktop_storage::Database;

use super::*;
use crate::accounts::MemorySecureStore;

fn storage() -> Storage {
    Storage::new(Database::open_in_memory().unwrap())
}

fn account(login: &str, endpoint: &str) -> Account {
    Account {
        login: login.to_owned(),
        endpoint: endpoint.to_owned(),
        token: String::new(),
        emails: Vec::new(),
        avatar_url: String::new(),
        id: 1,
        name: login.to_owned(),
        plan: None,
    }
}

fn persist(storage: &Storage, store: &MemorySecureStore, accounts: &[(Account, &str)]) {
    let users: Vec<Account> = accounts
        .iter()
        .map(|(account, _)| account.clone())
        .collect();
    save_accounts(storage, &users).unwrap();
    for (account, token) in accounts {
        store
            .set_item(&key_for_account(account), &account.login, token)
            .unwrap();
    }
}

#[test]
fn retains_multiple_users_and_their_tokens_at_one_endpoint() {
    let storage = storage();
    let store = MemorySecureStore::default();
    persist(
        &storage,
        &store,
        &[
            (account("mona", DOT_COM_API_ENDPOINT), "mona-token"),
            (account("hubot", DOT_COM_API_ENDPOINT), "hubot-token"),
        ],
    );
    let loaded = load_accounts(&storage, &store).unwrap();
    let tokens: Vec<(&str, &str)> = loaded
        .accounts
        .iter()
        .map(|account| (account.login.as_str(), account.token.as_str()))
        .collect();
    assert_eq!(tokens, [("mona", "mona-token"), ("hubot", "hubot-token")]);
    assert!(!loaded.is_save_needed);
}

#[test]
fn refreshes_the_same_endpoint_and_login_case_insensitively_without_changing_order() {
    let accounts = vec![
        account("mona", DOT_COM_API_ENDPOINT),
        account("hubot", DOT_COM_API_ENDPOINT),
    ];
    let mut renamed = account("MONA", DOT_COM_API_ENDPOINT);
    renamed.name = "Mona Lisa".to_owned();
    let updated = with_account(&accounts, renamed);
    let names: Vec<&str> = updated
        .iter()
        .map(|account| account.name.as_str())
        .collect();
    assert_eq!(names, ["Mona Lisa", "hubot"]);
}

#[test]
fn lists_github_com_accounts_before_enterprise_accounts() {
    let accounts = vec![account("joel", "https://ghe.example.com/api/v3")];
    let updated = with_account(&accounts, account("mona", DOT_COM_API_ENDPOINT));
    let logins: Vec<&str> = updated
        .iter()
        .map(|account| account.login.as_str())
        .collect();
    assert_eq!(logins, ["mona", "joel"]);
    let removed = without_account(&updated, &account("Mona", DOT_COM_API_ENDPOINT));
    assert_eq!(removed.len(), 1);
}

#[test]
fn migrates_ghe_com_users_still_using_api_v3_to_the_api_subdomain() {
    let storage = storage();
    let store = MemorySecureStore::default();
    let legacy = account("mona", "https://my-company.ghe.com/api/v3");
    save_accounts(&storage, &[legacy]).unwrap();
    store
        .set_item(
            &key_for_endpoint("https://api.my-company.ghe.com/"),
            "mona",
            "token",
        )
        .unwrap();
    let loaded = load_accounts(&storage, &store).unwrap();
    let [migrated] = loaded.accounts.as_slice() else {
        panic!("expected one account");
    };
    assert_eq!(migrated.endpoint, "https://api.my-company.ghe.com/");
    assert_eq!(migrated.token, "token");
    assert!(loaded.is_save_needed);
}

#[test]
fn does_not_migrate_ghes_users() {
    let storage = storage();
    let store = MemorySecureStore::default();
    persist(
        &storage,
        &store,
        &[(account("mona", "https://ghe.example.com/api/v3"), "token")],
    );
    let loaded = load_accounts(&storage, &store).unwrap();
    assert_eq!(
        loaded
            .accounts
            .first()
            .map(|account| account.endpoint.as_str()),
        Some("https://ghe.example.com/api/v3")
    );
    assert!(!loaded.is_save_needed);
}

#[test]
fn removes_accounts_whose_stored_credentials_are_unusable() {
    let storage = storage();
    let store = MemorySecureStore::default();
    let mona = account("mona", DOT_COM_API_ENDPOINT);
    persist(
        &storage,
        &store,
        &[(mona.clone(), "github-desktop-oauth:garbage")],
    );
    let loaded = load_accounts(&storage, &store).unwrap();
    assert_eq!(loaded.accounts, Vec::new());
    assert!(loaded.is_save_needed);
    assert_eq!(
        store.get_item(&key_for_account(&mona), "mona").unwrap(),
        None
    );
}

#[test]
fn keeps_accounts_without_a_stored_token() {
    let storage = storage();
    let store = MemorySecureStore::default();
    save_accounts(&storage, &[account("mona", DOT_COM_API_ENDPOINT)]).unwrap();
    let loaded = load_accounts(&storage, &store).unwrap();
    assert_eq!(loaded.accounts.first().map(Account::has_token), Some(false));
}

#[test]
fn keeps_the_last_of_duplicated_users() {
    let storage = storage();
    let store = MemorySecureStore::default();
    let mut second = account("mona", DOT_COM_API_ENDPOINT);
    second.id = 2;
    save_accounts(&storage, &[account("mona", DOT_COM_API_ENDPOINT), second]).unwrap();
    let loaded = load_accounts(&storage, &store).unwrap();
    let ids: Vec<i64> = loaded.accounts.iter().map(|account| account.id).collect();
    assert_eq!(ids, [2]);
}

#[test]
fn stores_tokens_and_users_separately() {
    let storage = storage();
    let store = MemorySecureStore::default();
    let mona = account("mona", DOT_COM_API_ENDPOINT).with_token("secret-token");
    store_token(
        &store,
        &mona,
        &OAuthToken::from_access_token("secret-token"),
    )
    .unwrap();
    save_accounts(&storage, std::slice::from_ref(&mona)).unwrap();
    let users = storage
        .run(|database| preferences::get_string(database, USERS_KEY))
        .unwrap()
        .unwrap();
    assert!(!users.contains("secret"));
    assert_eq!(
        load_accounts(&storage, &store).unwrap().accounts,
        vec![mona.clone()]
    );
    delete_token(&store, &mona).unwrap();
    assert_eq!(
        store.get_item(&key_for_account(&mona), "mona").unwrap(),
        None
    );
}
