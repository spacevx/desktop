use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_channel::Receiver;
use desktop_git::{
    AskpassHandler, CredentialHelperHandler, CredentialHelperStores, ExternalCredentialHelper, Git,
    SshClient, TrampolineCommandIdentifier, TrampolineEnvironment, TrampolineEnvironmentOptions,
    TrampolineServer, TrampolineTokens, git_user_agent, is_windows_open_ssh_available,
};
use desktop_storage::preferences;

use super::{
    accounts::{AccountsSlot, KnownRepositories, TrampolineAccounts},
    generic::GenericCredentials,
    popup::CredentialPopup,
    prompter::ChannelPrompter,
    ssh_secrets::StoredSshSecrets,
    vault::SecretVault,
};
use crate::{StateError, Storage};

pub const TRAMPOLINE_EXECUTABLE: &str = "desktop-trampoline.exe";
pub const USE_EXTERNAL_CREDENTIAL_HELPER_KEY: &str = "useExternalCredentialHelper";
pub const USE_WINDOWS_OPEN_SSH_KEY: &str = "useWindowsOpenSSH";
const SEARCHED_DIRECTORIES: usize = 2;

pub fn trampoline_in_directory(directory: &Path) -> Option<PathBuf> {
    let executable = directory.join(TRAMPOLINE_EXECUTABLE);
    executable.is_file().then_some(executable)
}

pub fn locate_trampoline() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    executable
        .ancestors()
        .skip(1)
        .take(SEARCHED_DIRECTORIES)
        .find_map(trampoline_in_directory)
}

pub struct CredentialSetup {
    pub git: Git,
    pub storage: Storage,
    pub vault: Arc<dyn SecretVault>,
    pub trampoline_executable: PathBuf,
    pub application_version: String,
}

pub struct CredentialServices {
    pub(crate) server: TrampolineServer,
    pub(crate) prompts: Receiver<CredentialPopup>,
    pub(crate) accounts: AccountsSlot,
    pub(crate) repositories: KnownRepositories,
    pub(crate) external_helper: ExternalCredentialHelper,
}

fn stored_flag(storage: &Storage, key: &str) -> bool {
    storage
        .run(|database| preferences::get_boolean(database, key))
        .unwrap_or_else(|error| {
            log::error!("Could not read the {key} setting: {error}");
            None
        })
        .unwrap_or(false)
}

async fn ssh_client(storage: &Storage) -> SshClient {
    if stored_flag(storage, USE_WINDOWS_OPEN_SSH_KEY) && is_windows_open_ssh_available().await {
        SshClient::WindowsOpenSsh
    } else {
        SshClient::Bundled
    }
}

struct Handlers {
    tokens: TrampolineTokens,
    prompter: Arc<ChannelPrompter>,
    accounts: Arc<TrampolineAccounts>,
    credentials: Arc<GenericCredentials>,
    ssh_secrets: Arc<StoredSshSecrets>,
    external_helper: ExternalCredentialHelper,
}

impl Handlers {
    fn register(self, server: TrampolineServer) -> TrampolineServer {
        let stores = CredentialHelperStores {
            accounts: self.accounts,
            credentials: self.credentials,
            prompter: Arc::<ChannelPrompter>::clone(&self.prompter),
        };
        let credential_helper = CredentialHelperHandler::new(self.tokens.clone(), stores)
            .with_external_helper(self.external_helper);
        let askpass = AskpassHandler::new(self.tokens, self.prompter, self.ssh_secrets);
        server
            .with_handler(TrampolineCommandIdentifier::Askpass, Arc::new(askpass))
            .with_handler(
                TrampolineCommandIdentifier::CredentialHelper,
                Arc::new(credential_helper),
            )
    }
}

impl CredentialServices {
    pub async fn start(setup: CredentialSetup) -> Result<(Git, Self), StateError> {
        let CredentialSetup {
            git,
            storage,
            vault,
            trampoline_executable,
            application_version,
        } = setup;
        let tokens = TrampolineTokens::new();
        let server = TrampolineServer::bind(tokens.clone())
            .await
            .map_err(|error| StateError::Message(error.to_string()))?;
        let options = TrampolineEnvironmentOptions {
            trampoline_executable,
            port: server.port(),
            user_agent: git_user_agent(&git, &application_version).await,
            ssh_client: ssh_client(&storage).await,
        };
        let ssh_secrets = Arc::new(StoredSshSecrets::new(Arc::clone(&vault)));
        let environment = TrampolineEnvironment::new(tokens.clone(), options)
            .with_ssh_secret_store(Arc::<StoredSshSecrets>::clone(&ssh_secrets));
        let external_helper = ExternalCredentialHelper::new(git.clone());
        if stored_flag(&storage, USE_EXTERNAL_CREDENTIAL_HELPER_KEY) {
            external_helper.enable();
        }
        let (sender, prompts) = async_channel::unbounded();
        let accounts = AccountsSlot::default();
        let repositories = KnownRepositories::default();
        let handlers = Handlers {
            tokens,
            prompter: Arc::new(ChannelPrompter::new(sender)),
            accounts: Arc::new(TrampolineAccounts::new(
                accounts.clone(),
                repositories.clone(),
            )),
            credentials: Arc::new(GenericCredentials::new(storage, vault)),
            ssh_secrets,
            external_helper: external_helper.clone(),
        };
        let server = handlers.register(server);
        let git = git.with_execution_environment(Arc::new(environment));
        let services = Self {
            server,
            prompts,
            accounts,
            repositories,
            external_helper,
        };
        Ok((git, services))
    }

    pub const fn port(&self) -> u16 {
        self.server.port()
    }

    pub fn prompts(&self) -> Receiver<CredentialPopup> {
        self.prompts.clone()
    }

    pub fn accounts(&self) -> AccountsSlot {
        self.accounts.clone()
    }

    pub fn repositories(&self) -> KnownRepositories {
        self.repositories.clone()
    }

    pub async fn serve(self) -> Result<(), StateError> {
        self.server
            .serve()
            .await
            .map_err(|error| StateError::Message(error.to_string()))
    }
}
