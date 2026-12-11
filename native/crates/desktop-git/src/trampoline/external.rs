use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::{Git, GitCommand};

use super::{credential::Credential, error::TrampolineError, tokens::TokenContext};

const HELPER_RESET: &str = "credential.helper=";
const HELPER: &str = "credential.helper=manager";
const INTERACTIVE_VARIABLE: &str = "GCM_INTERACTIVE";
const SOFTWARE_RENDERING_VARIABLE: &str = "GCM_GUI_SOFTWARE_RENDERING";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Fill,
    Approve,
    Reject,
}

impl Operation {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Fill => "fill",
            Self::Approve => "approve",
            Self::Reject => "reject",
        }
    }
}

#[derive(Clone)]
pub struct ExternalCredentialHelper {
    git: Git,
    is_enabled: Arc<AtomicBool>,
    has_software_rendering: bool,
}

impl ExternalCredentialHelper {
    pub fn new(git: Git) -> Self {
        Self {
            git,
            is_enabled: Arc::new(AtomicBool::new(false)),
            has_software_rendering: false,
        }
    }

    #[must_use]
    pub const fn with_software_rendering(mut self) -> Self {
        self.has_software_rendering = true;
        self
    }

    pub fn enable(&self) {
        self.is_enabled.store(true, Ordering::Relaxed);
    }

    pub fn disable(&self) {
        self.is_enabled.store(false, Ordering::Relaxed);
    }

    pub fn is_enabled(&self) -> bool {
        self.is_enabled.load(Ordering::Relaxed)
    }

    fn command(
        &self,
        operation: Operation,
        credential: &Credential,
        context: &TokenContext,
    ) -> Result<GitCommand, TrampolineError> {
        let interactive = if context.is_background_task { "0" } else { "1" };
        let mut command = GitCommand::new("credential", &context.path)
            .args(["-c", HELPER_RESET, "-c", HELPER, "credential"])
            .arg(operation.as_str())
            .stdin(credential.format()?)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ASKPASS", "")
            .env("TERM", "dumb")
            .env(INTERACTIVE_VARIABLE, interactive);
        if self.has_software_rendering {
            command = command.env(SOFTWARE_RENDERING_VARIABLE, "1");
        }
        Ok(command)
    }

    async fn run(
        &self,
        operation: Operation,
        credential: &Credential,
        context: &TokenContext,
    ) -> Result<Credential, TrampolineError> {
        let command = self.command(operation, credential, context)?;
        let output = self.git.run(command).await.map_err(|error| {
            let exit_code = error.failure().map(|failure| failure.output.exit_code);
            TrampolineError::Store(format!(
                "the external credential helper could not {} the credential (exit code {exit_code:?})",
                operation.as_str()
            ))
        })?;
        Ok(Credential::parse(&output.stdout_text()))
    }

    pub async fn fill(
        &self,
        credential: &Credential,
        context: &TokenContext,
    ) -> Result<Credential, TrampolineError> {
        self.run(Operation::Fill, credential, context).await
    }

    pub async fn approve(
        &self,
        credential: &Credential,
        context: &TokenContext,
    ) -> Result<(), TrampolineError> {
        self.run(Operation::Approve, credential, context)
            .await
            .map(drop)
    }

    pub async fn reject(
        &self,
        credential: &Credential,
        context: &TokenContext,
    ) -> Result<(), TrampolineError> {
        self.run(Operation::Reject, credential, context)
            .await
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use std::{ffi::OsString, path::PathBuf};

    use super::{ExternalCredentialHelper, Operation};
    use crate::{
        test_support::git,
        trampoline::{credential::Credential, tokens::TokenContext},
    };

    fn context(is_background_task: bool) -> TokenContext {
        TokenContext {
            path: PathBuf::from("C:/repository"),
            is_background_task,
            fallback_account: None,
        }
    }

    fn variable(command: &crate::GitCommand, name: &str) -> Option<OsString> {
        command
            .variables
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, value)| value.clone())
    }

    #[test]
    fn runs_git_credential_with_only_the_manager_helper() {
        let helper = ExternalCredentialHelper::new(git());
        let credential = Credential::parse("protocol=https\nhost=example.com\n");
        let command = helper
            .command(Operation::Fill, &credential, &context(false))
            .unwrap();
        assert_eq!(
            command.display_arguments(),
            [
                "-c",
                "credential.helper=",
                "-c",
                "credential.helper=manager",
                "credential",
                "fill"
            ]
        );
        assert_eq!(
            command.stdin.as_deref(),
            Some(b"protocol=https\nhost=example.com\n".as_slice())
        );
        assert_eq!(variable(&command, "GIT_TERMINAL_PROMPT").unwrap(), "0");
        assert_eq!(variable(&command, "GIT_ASKPASS").unwrap(), "");
        assert_eq!(variable(&command, "GCM_INTERACTIVE").unwrap(), "1");
        assert_eq!(variable(&command, "GCM_GUI_SOFTWARE_RENDERING"), None);
    }

    #[test]
    fn never_lets_the_helper_prompt_during_background_work() {
        let helper = ExternalCredentialHelper::new(git()).with_software_rendering();
        let command = helper
            .command(Operation::Reject, &Credential::default(), &context(true))
            .unwrap();
        assert_eq!(command.display_arguments().last().unwrap(), "reject");
        assert_eq!(variable(&command, "GCM_INTERACTIVE").unwrap(), "0");
        assert_eq!(
            variable(&command, "GCM_GUI_SOFTWARE_RENDERING").unwrap(),
            "1"
        );
    }

    #[test]
    fn is_disabled_until_enabled() {
        let helper = ExternalCredentialHelper::new(git());
        let shared = helper.clone();
        assert!(!helper.is_enabled());
        shared.enable();
        assert!(helper.is_enabled());
        shared.disable();
        assert!(!helper.is_enabled());
    }
}
