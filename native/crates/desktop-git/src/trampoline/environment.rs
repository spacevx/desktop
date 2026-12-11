use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use regex::Regex;

use crate::{
    BoxFuture, CommandFailure, ExecutionEnvironment, ExecutionOutcome, ExecutionRequest,
    ExecutionSession, Git, GitCommand, GitError, GitErrorKind, description_for_error,
};

use super::{
    parser::TOKEN_VARIABLE,
    ssh_secrets::SshSecretStore,
    tokens::{TokenContext, TrampolineToken, TrampolineTokens},
};

pub const CREDENTIAL_HELPER_ARGUMENT: &str = "--credential-helper";
const PORT_VARIABLE: &str = "DESKTOP_PORT";
const CONFIG_PARAMETERS_VARIABLE: &str = "GIT_CONFIG_PARAMETERS";
const HELPER_RESET_PARAMETER: &str = "'credential.helper='";
const HELPER_KEY: &str = "credential.helper=";
const WINDOWS_OPEN_SSH_PATH: &str = "C:/Windows/System32/OpenSSH/ssh.exe";
const UNSUPPORTED_OPEN_SSH_ARCHITECTURE: &str = "aarch64";
const CANCELLED_AUTHENTICATION: &str = "Authentication failed: user cancelled authentication";
const UNKNOWN_VERSION: &str = "unknown";
const PLATFORM: &str = "win32";

static PROMPTS_DISABLED: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^fatal: could not read .*?: terminal prompts disabled\n$").ok());
static GIT_VERSION: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"git version (.*)").ok());

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SshClient {
    #[default]
    Bundled,
    WindowsOpenSsh,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrampolineEnvironmentOptions {
    pub trampoline_executable: PathBuf,
    pub port: u16,
    pub user_agent: String,
    pub ssh_client: SshClient,
}

pub struct TrampolineEnvironment {
    tokens: TrampolineTokens,
    options: TrampolineEnvironmentOptions,
    ssh_secrets: Option<Arc<dyn SshSecretStore>>,
}

fn single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

fn credential_helper_command(executable: &Path) -> String {
    let executable = executable.to_string_lossy().replace('\\', "/");
    format!(
        "!{} {CREDENTIAL_HELPER_ARGUMENT}",
        single_quoted(&executable)
    )
}

fn config_parameters(existing: Option<&OsStr>, executable: &Path) -> OsString {
    let mut parameters = OsString::new();
    if let Some(existing) = existing.filter(|existing| !existing.is_empty()) {
        parameters.push(existing);
        parameters.push(" ");
    }
    let helper = format!("{HELPER_KEY}{}", credential_helper_command(executable));
    parameters.push(HELPER_RESET_PARAMETER);
    parameters.push(" ");
    parameters.push(single_quoted(&helper));
    parameters
}

fn architecture() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        other => other,
    }
}

pub async fn git_user_agent(git: &Git, application_version: &str) -> String {
    let command = GitCommand::new("version", git.installation().root()).arg("--version");
    let version = match git.run(command).await {
        Ok(output) => GIT_VERSION
            .as_ref()
            .and_then(|pattern| {
                let text = output.stdout_text();
                let version = pattern.captures(&text)?.get(1)?.as_str().trim_end();
                Some(version.to_owned())
            })
            .unwrap_or_else(|| UNKNOWN_VERSION.to_owned()),
        Err(error) => {
            log::warn!("Could not get git version information: {error}");
            UNKNOWN_VERSION.to_owned()
        }
    };
    format!(
        "git/{version} (GitHub Desktop/{application_version}; {PLATFORM} {})",
        architecture()
    )
}

pub async fn is_windows_open_ssh_available() -> bool {
    std::env::consts::ARCH != UNSUPPORTED_OPEN_SSH_ARCHITECTURE
        && async_fs::metadata(WINDOWS_OPEN_SSH_PATH).await.is_ok()
}

impl TrampolineEnvironment {
    pub fn new(tokens: TrampolineTokens, options: TrampolineEnvironmentOptions) -> Self {
        Self {
            tokens,
            options,
            ssh_secrets: None,
        }
    }

    #[must_use]
    pub fn with_ssh_secret_store(mut self, store: Arc<dyn SshSecretStore>) -> Self {
        self.ssh_secrets = Some(store);
        self
    }

    fn variables(
        &self,
        token: &TrampolineToken,
        existing_parameters: Option<&OsStr>,
    ) -> Vec<(OsString, OsString)> {
        let executable = &self.options.trampoline_executable;
        let mut variables: Vec<(OsString, OsString)> = vec![
            (PORT_VARIABLE.into(), self.options.port.to_string().into()),
            (TOKEN_VARIABLE.into(), token.as_str().into()),
            ("GIT_ASKPASS".into(), OsString::new()),
            (
                CONFIG_PARAMETERS_VARIABLE.into(),
                config_parameters(existing_parameters, executable),
            ),
            ("GIT_USER_AGENT".into(), (&self.options.user_agent).into()),
            ("SSH_ASKPASS".into(), executable.into()),
            ("DISPLAY".into(), ".".into()),
        ];
        match self.options.ssh_client {
            SshClient::Bundled => {}
            SshClient::WindowsOpenSsh => {
                variables.push(("GIT_SSH_COMMAND".into(), WINDOWS_OPEN_SSH_PATH.into()));
            }
        }
        variables
    }
}

impl ExecutionEnvironment for TrampolineEnvironment {
    fn begin(&self, request: &ExecutionRequest<'_>) -> Result<Box<dyn ExecutionSession>, GitError> {
        let token = self.tokens.request(TokenContext {
            path: request.path.to_path_buf(),
            is_background_task: request.is_background_task,
            fallback_account: request.fallback_account.cloned(),
        });
        let existing_parameters = request.environment.get(CONFIG_PARAMETERS_VARIABLE);
        let variables = self.variables(&token, existing_parameters);
        Ok(Box::new(TrampolineSession {
            token,
            tokens: self.tokens.clone(),
            variables,
            ssh_secrets: self.ssh_secrets.clone(),
        }))
    }
}

struct TrampolineSession {
    token: TrampolineToken,
    tokens: TrampolineTokens,
    variables: Vec<(OsString, OsString)>,
    ssh_secrets: Option<Arc<dyn SshSecretStore>>,
}

impl TrampolineSession {
    async fn conclude(&self, outcome: ExecutionOutcome) {
        let Some(revoked) = self.tokens.revoke(&self.token) else {
            return;
        };
        let is_ssh_authentication_failure = matches!(
            outcome.error,
            Some(GitErrorKind::SshAuthenticationFailed | GitErrorKind::SshPermissionDenied)
        );
        if revoked.context.is_background_task || !is_ssh_authentication_failure {
            return;
        }
        let (Some(store), Some(key)) = (&self.ssh_secrets, &revoked.most_recent_ssh_secret) else {
            return;
        };
        log::info!("SSH auth failed, deleting the stored {}", key.description());
        if let Err(error) = store.delete(key).await {
            log::error!("Could not delete the {}: {error}", key.description());
        }
    }
}

impl ExecutionSession for TrampolineSession {
    fn variables(&self) -> Vec<(OsString, OsString)> {
        self.variables.clone()
    }

    fn failure_description(&self, failure: &CommandFailure) -> Option<String> {
        let is_prompt_failure = PROMPTS_DISABLED
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(&failure.message));
        if !is_prompt_failure || !self.tokens.has_rejected_credentials(self.token.as_str()) {
            return None;
        }
        let description = description_for_error(GitErrorKind::HttpsAuthenticationFailed, "");
        Some(description.unwrap_or_else(|| CANCELLED_AUTHENTICATION.to_owned()))
    }

    fn finish(self: Box<Self>, outcome: ExecutionOutcome) -> BoxFuture<'static, ()> {
        Box::pin(async move { self.conclude(outcome).await })
    }
}

impl Drop for TrampolineSession {
    fn drop(&mut self) {
        self.tokens.revoke(&self.token);
    }
}

#[cfg(test)]
mod tests;
