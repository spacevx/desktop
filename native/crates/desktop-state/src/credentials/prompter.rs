use async_channel::Sender;
use desktop_git::{BoxFuture, GitAccount, HostTrust, Prompter, SecretResponse, SshHostPrompt};
use desktop_models::{AccountIdentity, Repository};

use super::popup::{
    CredentialPopup, GenericAuthenticationRequest, PromptReply, SshHostRequest, SshSecretKind,
    SshSecretRequest,
};

pub struct ChannelPrompter {
    prompts: Sender<CredentialPopup>,
}

impl ChannelPrompter {
    pub fn new(prompts: Sender<CredentialPopup>) -> Self {
        Self { prompts }
    }

    async fn ask<T: Send>(
        &self,
        popup: impl FnOnce(PromptReply<T>) -> CredentialPopup + Send,
    ) -> Option<T> {
        let (sender, receiver) = async_channel::bounded(1);
        self.prompts
            .send(popup(PromptReply::new(sender)))
            .await
            .ok()?;
        receiver.recv().await.ok()
    }

    async fn secret(&self, kind: SshSecretKind) -> SecretResponse {
        let answer = self
            .ask(|reply| CredentialPopup::SshSecret(SshSecretRequest { kind, reply }))
            .await;
        answer.unwrap_or(SecretResponse::Cancelled)
    }
}

impl Prompter for ChannelPrompter {
    fn confirm_ssh_host<'a>(&'a self, host: &'a SshHostPrompt) -> BoxFuture<'a, HostTrust> {
        Box::pin(async move {
            let host = host.clone();
            let answer = self
                .ask(|reply| CredentialPopup::AddSshHost(SshHostRequest { host, reply }))
                .await;
            answer.unwrap_or(HostTrust::Rejected)
        })
    }

    fn ssh_key_passphrase<'a>(&'a self, key_path: &'a str) -> BoxFuture<'a, SecretResponse> {
        Box::pin(self.secret(SshSecretKind::KeyPassphrase {
            key_path: key_path.to_owned(),
        }))
    }

    fn ssh_user_password<'a>(&'a self, username: &'a str) -> BoxFuture<'a, SecretResponse> {
        Box::pin(self.secret(SshSecretKind::UserPassword {
            username: username.to_owned(),
        }))
    }

    fn generic_git_authentication<'a>(
        &'a self,
        endpoint: &'a str,
        username: Option<&'a str>,
    ) -> BoxFuture<'a, Option<GitAccount>> {
        Box::pin(async move {
            let request = |reply| {
                CredentialPopup::GenericAuthentication(GenericAuthenticationRequest {
                    remote_url: endpoint.to_owned(),
                    username: username.map(str::to_owned),
                    reply,
                })
            };
            self.ask(request).await.flatten()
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
        Box::pin(async move { repository })
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use desktop_git::{
        GitAccount, HostTrust, Prompter, SecretResponse, SecretRetention, SshHostPrompt,
    };
    use futures_lite::future::block_on;

    use super::ChannelPrompter;
    use crate::credentials::popup::CredentialPopup;

    fn host() -> SshHostPrompt {
        SshHostPrompt {
            host: "github.com".to_owned(),
            ip: "140.82.121.3".to_owned(),
            key_type: "ED25519".to_owned(),
            fingerprint: "SHA256:abc".to_owned(),
        }
    }

    #[test]
    fn answers_immediately_when_no_interface_listens() {
        let (sender, receiver) = async_channel::unbounded();
        drop(receiver);
        let prompter = ChannelPrompter::new(sender);
        assert_eq!(
            block_on(prompter.confirm_ssh_host(&host())),
            HostTrust::Rejected
        );
        assert_eq!(
            block_on(prompter.ssh_key_passphrase("C:/id_rsa")),
            SecretResponse::Cancelled
        );
        assert_eq!(
            block_on(prompter.generic_git_authentication("https://example.com/", None)),
            None
        );
    }

    #[test]
    fn treats_a_dropped_popup_as_a_cancellation() {
        let (sender, receiver) = async_channel::unbounded();
        let prompter = ChannelPrompter::new(sender);
        let interface = thread::spawn(move || drop(block_on(receiver.recv()).unwrap()));
        assert_eq!(
            block_on(prompter.ssh_user_password("git@example.com")),
            SecretResponse::Cancelled
        );
        interface.join().unwrap();
    }

    #[test]
    fn blocks_until_the_user_answers() {
        let (sender, receiver) = async_channel::unbounded();
        let prompter = ChannelPrompter::new(sender);
        let interface = thread::spawn(move || {
            for _ in 0..3 {
                match block_on(receiver.recv()).unwrap() {
                    CredentialPopup::AddSshHost(request) => request.reply.send(HostTrust::Trusted),
                    CredentialPopup::SshSecret(request) => {
                        request.submit("secret".to_owned(), SecretRetention::Remember);
                    }
                    CredentialPopup::GenericAuthentication(request) => {
                        assert_eq!(request.username.as_deref(), Some("mona"));
                        request.submit("mona".to_owned(), "hunter2".to_owned());
                    }
                    popup @ (CredentialPopup::ReauthorizationRequired { .. }
                    | CredentialPopup::WorkflowPushRejected { .. }) => {
                        panic!("unexpected popup {popup:?}")
                    }
                }
            }
        });
        assert_eq!(
            block_on(prompter.confirm_ssh_host(&host())),
            HostTrust::Trusted
        );
        assert_eq!(
            block_on(prompter.ssh_key_passphrase("C:/id_rsa")),
            SecretResponse::Provided {
                secret: "secret".to_owned(),
                retention: SecretRetention::Remember,
            }
        );
        assert_eq!(
            block_on(prompter.generic_git_authentication("https://example.com/", Some("mona"))),
            Some(GitAccount {
                login: "mona".to_owned(),
                endpoint: "https://example.com/".to_owned(),
                token: "hunter2".to_owned(),
            })
        );
        interface.join().unwrap();
    }
}
