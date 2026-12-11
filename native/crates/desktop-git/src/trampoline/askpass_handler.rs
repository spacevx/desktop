use std::sync::Arc;

use crate::BoxFuture;

use super::{
    askpass::{AskpassPrompt, SshHostPrompt},
    command::{TrampolineCommand, TrampolineCommandHandler},
    prompter::{HostTrust, Prompter, SecretResponse, SecretRetention},
    ssh_secrets::{SshSecretKey, SshSecretStore},
    tokens::{TokenContext, TrampolineTokens},
};

const TRUST_HOST: &str = "yes";
const REJECT_HOST: &str = "no";

pub struct AskpassHandler {
    tokens: TrampolineTokens,
    prompter: Arc<dyn Prompter>,
    secrets: Arc<dyn SshSecretStore>,
}

impl AskpassHandler {
    pub fn new(
        tokens: TrampolineTokens,
        prompter: Arc<dyn Prompter>,
        secrets: Arc<dyn SshSecretStore>,
    ) -> Self {
        Self {
            tokens,
            prompter,
            secrets,
        }
    }

    async fn host_authenticity(
        &self,
        context: &TokenContext,
        host: &SshHostPrompt,
    ) -> Option<String> {
        if context.is_background_task {
            log::debug!("handleSSHHostAuthenticity: background task environment, skipping prompt");
            return None;
        }
        let answer = match self.prompter.confirm_ssh_host(host).await {
            HostTrust::Trusted => TRUST_HOST,
            HostTrust::Rejected => REJECT_HOST,
        };
        Some(answer.to_owned())
    }

    async fn prompt(&self, key: &SshSecretKey) -> SecretResponse {
        match key {
            SshSecretKey::KeyPassphrase { key_path } => {
                self.prompter.ssh_key_passphrase(key_path).await
            }
            SshSecretKey::UserPassword { username } => {
                self.prompter.ssh_user_password(username).await
            }
        }
    }

    async fn secret(
        &self,
        token: &str,
        context: &TokenContext,
        key: SshSecretKey,
    ) -> Option<String> {
        if let Some(stored) = self.secrets.get(&key).await {
            self.tokens.set_most_recent_ssh_secret(token, Some(key));
            return Some(stored);
        }
        if context.is_background_task {
            log::debug!(
                "{}: background task environment, skipping prompt",
                key.description()
            );
            return None;
        }
        match self.prompt(&key).await {
            SecretResponse::Provided {
                secret,
                retention: SecretRetention::Remember,
            } => {
                self.tokens
                    .set_most_recent_ssh_secret(token, Some(key.clone()));
                if let Err(error) = self.secrets.set(&key, &secret).await {
                    log::error!("Could not store the {}: {error}", key.description());
                }
                Some(secret)
            }
            SecretResponse::Provided {
                secret,
                retention: SecretRetention::Forget,
            } => {
                self.tokens.set_most_recent_ssh_secret(token, None);
                Some(secret)
            }
            SecretResponse::Cancelled => {
                self.tokens.set_most_recent_ssh_secret(token, None);
                Some(String::new())
            }
        }
    }
}

impl TrampolineCommandHandler for AskpassHandler {
    fn handle<'a>(&'a self, command: &'a TrampolineCommand) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            let [prompt] = command.parameters.as_slice() else {
                return None;
            };
            let context = self.tokens.context(&command.token)?;
            let token = command.token.as_str();
            match AskpassPrompt::classify(prompt) {
                AskpassPrompt::SshHostAuthenticity(host) => {
                    self.host_authenticity(&context, &host).await
                }
                AskpassPrompt::SshKeyPassphrase { key_path } => {
                    let key = SshSecretKey::KeyPassphrase { key_path };
                    self.secret(token, &context, key).await
                }
                AskpassPrompt::SshUserPassword { username } => {
                    let key = SshSecretKey::UserPassword { username };
                    self.secret(token, &context, key).await
                }
                AskpassPrompt::Unsupported => None,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

    use super::AskpassHandler;
    use crate::{
        test_support::block_on,
        trampoline::{
            command::{TrampolineCommand, TrampolineCommandHandler, TrampolineCommandIdentifier},
            fakes::{FakePrompter, FakeSshSecrets},
            prompter::{HostTrust, SecretResponse, SecretRetention},
            ssh_secrets::SshSecretKey,
            tokens::{TokenContext, TrampolineToken, TrampolineTokens},
        },
    };

    const HOST_PROMPT: &str = "The authenticity of host 'github.com (140.82.121.3)' can't be established.\nRSA key fingerprint is SHA256:nThbg6kXUpJWGl7E1IGOCspRomTxdCARLviKw6E5SY8.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
    const PASSPHRASE_PROMPT: &str = "Enter passphrase for key '/c/Users/mona/.ssh/id_rsa': ";
    const PASSWORD_PROMPT: &str = "git@example.com's password: ";

    struct Harness {
        tokens: TrampolineTokens,
        prompter: Arc<FakePrompter>,
        secrets: Arc<FakeSshSecrets>,
        handler: AskpassHandler,
    }

    impl Harness {
        fn new() -> Self {
            let tokens = TrampolineTokens::new();
            let prompter = Arc::new(FakePrompter::default());
            let secrets = Arc::new(FakeSshSecrets::default());
            let handler = AskpassHandler::new(
                tokens.clone(),
                Arc::<FakePrompter>::clone(&prompter),
                Arc::<FakeSshSecrets>::clone(&secrets),
            );
            Self {
                tokens,
                prompter,
                secrets,
                handler,
            }
        }

        fn token(&self, is_background_task: bool) -> TrampolineToken {
            self.tokens.request(TokenContext {
                path: PathBuf::from("C:/repo"),
                is_background_task,
                fallback_account: None,
            })
        }

        fn ask(&self, token: &TrampolineToken, parameters: &[&str]) -> Option<String> {
            let command = TrampolineCommand {
                identifier: TrampolineCommandIdentifier::Askpass,
                token: token.as_str().to_owned(),
                parameters: parameters.iter().map(|value| (*value).to_owned()).collect(),
                environment_variables: BTreeMap::new(),
                stdin: String::new(),
            };
            block_on(self.handler.handle(&command))
        }

        fn answer(&self, secret: &str, retention: SecretRetention) {
            *self.prompter.secret.lock().unwrap() = Some(SecretResponse::Provided {
                secret: secret.to_owned(),
                retention,
            });
        }
    }

    fn passphrase_key() -> SshSecretKey {
        SshSecretKey::KeyPassphrase {
            key_path: "c:/Users/mona/.ssh/id_rsa".to_owned(),
        }
    }

    #[test]
    fn answers_the_host_key_confirmation_with_the_choice_of_the_user() {
        let harness = Harness::new();
        let token = harness.token(false);
        assert_eq!(harness.ask(&token, &[HOST_PROMPT]).unwrap(), "no");
        *harness.prompter.host_trust.lock().unwrap() = Some(HostTrust::Trusted);
        assert_eq!(harness.ask(&token, &[HOST_PROMPT]).unwrap(), "yes");
        let prompts = harness.prompter.host_prompts.lock().unwrap();
        assert_eq!(prompts.len(), 2);
        assert_eq!(prompts[0].host, "github.com");
        assert_eq!(prompts[0].key_type, "RSA");
    }

    #[test]
    fn never_prompts_during_background_work() {
        let harness = Harness::new();
        let token = harness.token(true);
        for prompt in [HOST_PROMPT, PASSPHRASE_PROMPT, PASSWORD_PROMPT] {
            assert_eq!(harness.ask(&token, &[prompt]), None);
        }
        assert!(harness.prompter.host_prompts.lock().unwrap().is_empty());
        assert!(harness.prompter.secret_prompts.lock().unwrap().is_empty());
    }

    #[test]
    fn returns_a_stored_secret_without_prompting_even_in_background() {
        let harness = Harness::new();
        harness
            .secrets
            .secrets
            .lock()
            .unwrap()
            .insert(passphrase_key(), "stored".to_owned());
        let token = harness.token(true);
        assert_eq!(harness.ask(&token, &[PASSPHRASE_PROMPT]).unwrap(), "stored");
        assert!(harness.prompter.secret_prompts.lock().unwrap().is_empty());
        assert_eq!(
            harness.tokens.most_recent_ssh_secret(token.as_str()),
            Some(passphrase_key())
        );
    }

    #[test]
    fn stores_the_secret_the_user_asked_to_remember() {
        let harness = Harness::new();
        let token = harness.token(false);
        harness.answer("hunter2", SecretRetention::Remember);
        assert_eq!(harness.ask(&token, &[PASSWORD_PROMPT]).unwrap(), "hunter2");
        let key = SshSecretKey::UserPassword {
            username: "git@example.com".to_owned(),
        };
        assert_eq!(
            harness.secrets.secrets.lock().unwrap().get(&key).unwrap(),
            "hunter2"
        );
        assert_eq!(
            harness.tokens.most_recent_ssh_secret(token.as_str()),
            Some(key)
        );
        assert_eq!(
            harness.prompter.secret_prompts.lock().unwrap().as_slice(),
            ["git@example.com"]
        );
    }

    #[test]
    fn forgets_the_pending_secret_when_a_later_answer_is_not_remembered() {
        let harness = Harness::new();
        let token = harness.token(false);
        harness.answer("first", SecretRetention::Remember);
        harness.ask(&token, &[PASSPHRASE_PROMPT]);
        harness.secrets.secrets.lock().unwrap().clear();
        harness.answer("second", SecretRetention::Forget);
        assert_eq!(harness.ask(&token, &[PASSPHRASE_PROMPT]).unwrap(), "second");
        assert_eq!(harness.tokens.most_recent_ssh_secret(token.as_str()), None);
        assert!(harness.secrets.secrets.lock().unwrap().is_empty());
    }

    #[test]
    fn answers_with_an_empty_secret_when_the_prompt_is_cancelled() {
        let harness = Harness::new();
        let token = harness.token(false);
        assert_eq!(harness.ask(&token, &[PASSPHRASE_PROMPT]).unwrap(), "");
        assert_eq!(
            harness.prompter.secret_prompts.lock().unwrap().as_slice(),
            ["c:/Users/mona/.ssh/id_rsa"]
        );
    }

    #[test]
    fn ignores_other_prompts_and_unexpected_parameter_counts() {
        let harness = Harness::new();
        let token = harness.token(false);
        assert_eq!(
            harness.ask(&token, &["Username for 'https://github.com': "]),
            None
        );
        assert_eq!(harness.ask(&token, &[]), None);
        assert_eq!(harness.ask(&token, &[PASSWORD_PROMPT, "extra"]), None);
        harness.tokens.revoke(&token);
        assert_eq!(harness.ask(&token, &[PASSWORD_PROMPT]), None);
    }
}
