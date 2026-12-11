mod accounts;
mod auth_errors;
mod generic;
mod global;
mod popup;
mod prompter;
mod service;
mod ssh_secrets;
mod vault;

pub use self::{
    accounts::{
        AccountCredentials, AccountsSlot, KnownRepositories, SignedOutAccounts, TrampolineAccounts,
    },
    auth_errors::{credential_popup_for_error, remote_message},
    generic::{GENERIC_USERNAME_KEY_PREFIX, GenericCredentials, key_for_endpoint},
    global::Credentials,
    popup::{
        CredentialPopup, GenericAuthenticationRequest, PromptReply, SshHostRequest, SshSecretKind,
        SshSecretRequest,
    },
    prompter::ChannelPrompter,
    service::{
        CredentialServices, CredentialSetup, TRAMPOLINE_EXECUTABLE,
        USE_EXTERNAL_CREDENTIAL_HELPER_KEY, USE_WINDOWS_OPEN_SSH_KEY, locate_trampoline,
        trampoline_in_directory,
    },
    ssh_secrets::{StoredSshSecrets, file_sha256, ssh_secret_service},
    vault::{MemoryVault, SecretVault, WindowsCredentialVault, vault_target},
};
