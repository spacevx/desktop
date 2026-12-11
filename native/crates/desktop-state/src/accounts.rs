mod avatars;
mod environment;
mod find_account;
mod generic_git_auth;
mod git_credentials;
mod persistence;
mod store;

pub use self::{
    environment::{
        AccountsEnvironment, BrowserLauncher, CredentialManager, MemorySecureStore, SecureStore,
    },
    find_account::{account_for_endpoint, find_account_for_remote_url},
    generic_git_auth::{
        delete_generic_credential, generic_password, generic_username, set_generic_credential,
        set_generic_password, set_generic_username,
    },
    git_credentials::{SignedInAccounts, share_accounts_with_git},
    store::AccountsStore,
};
