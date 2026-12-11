use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use async_channel::Sender;
use desktop_git::{GitAccount, HostTrust, SecretResponse, SecretRetention, SshHostPrompt};

pub struct PromptReply<T>(Arc<Mutex<Option<Sender<T>>>>);

impl<T> PromptReply<T> {
    pub(crate) fn new(sender: Sender<T>) -> Self {
        Self(Arc::new(Mutex::new(Some(sender))))
    }

    pub fn detached() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }

    pub fn send(&self, value: T) {
        let sender = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(sender) = sender {
            let _closed = sender.try_send(value);
        }
    }
}

impl<T> Clone for PromptReply<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for PromptReply<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Eq for PromptReply<T> {}

impl<T> fmt::Debug for PromptReply<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PromptReply")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenericAuthenticationRequest {
    pub remote_url: String,
    pub username: Option<String>,
    pub reply: PromptReply<Option<GitAccount>>,
}

impl GenericAuthenticationRequest {
    pub fn submit(&self, login: String, password: String) {
        self.reply.send(Some(GitAccount {
            login,
            endpoint: self.remote_url.clone(),
            token: password,
        }));
    }

    pub fn cancel(&self) {
        self.reply.send(None);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SshHostRequest {
    pub host: SshHostPrompt,
    pub reply: PromptReply<HostTrust>,
}

impl SshHostRequest {
    pub fn message(&self) -> String {
        let SshHostPrompt {
            host,
            ip,
            key_type,
            fingerprint,
        } = &self.host;
        format!(
            "The authenticity of host '{host} ({ip})' can't be established. {key_type} key fingerprint is {fingerprint}."
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SshSecretKind {
    KeyPassphrase { key_path: String },
    UserPassword { username: String },
}

impl SshSecretKind {
    pub const fn dialog_id(&self) -> &'static str {
        match self {
            Self::KeyPassphrase { .. } => "ssh-key-passphrase",
            Self::UserPassword { .. } => "ssh-user-password",
        }
    }

    pub const fn title(&self) -> &'static str {
        match self {
            Self::KeyPassphrase { .. } => "SSH Key Passphrase",
            Self::UserPassword { .. } => "SSH User Password",
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::KeyPassphrase { key_path } => format!("Enter passphrase for key '{key_path}':"),
            Self::UserPassword { username } => format!("Enter password for '{username}':"),
        }
    }

    pub const fn remember_label(&self) -> &'static str {
        match self {
            Self::KeyPassphrase { .. } => "Remember passphrase",
            Self::UserPassword { .. } => "Remember password",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SshSecretRequest {
    pub kind: SshSecretKind,
    pub reply: PromptReply<SecretResponse>,
}

impl SshSecretRequest {
    pub fn submit(&self, secret: String, retention: SecretRetention) {
        self.reply
            .send(SecretResponse::Provided { secret, retention });
    }

    pub fn cancel(&self) {
        self.reply.send(SecretResponse::Cancelled);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredentialPopup {
    GenericAuthentication(GenericAuthenticationRequest),
    AddSshHost(SshHostRequest),
    SshSecret(SshSecretRequest),
    ReauthorizationRequired {
        organization: String,
        endpoint: String,
    },
    WorkflowPushRejected {
        rejected_path: String,
    },
}

#[cfg(test)]
mod tests {
    use desktop_git::{GitAccount, SecretResponse, SecretRetention, SshHostPrompt};

    use super::{
        GenericAuthenticationRequest, PromptReply, SshHostRequest, SshSecretKind, SshSecretRequest,
    };

    #[test]
    fn answers_once_and_ignores_later_answers() {
        let (sender, receiver) = async_channel::bounded(2);
        let request = GenericAuthenticationRequest {
            remote_url: "https://git.example.com/repo.git".to_owned(),
            username: None,
            reply: PromptReply::new(sender),
        };
        request.submit("mona".to_owned(), "hunter2".to_owned());
        request.cancel();
        assert_eq!(
            receiver.try_recv().unwrap(),
            Some(GitAccount {
                login: "mona".to_owned(),
                endpoint: "https://git.example.com/repo.git".to_owned(),
                token: "hunter2".to_owned(),
            })
        );
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn closes_the_channel_when_every_copy_is_dropped() {
        let (sender, receiver) = async_channel::bounded::<SecretResponse>(1);
        let request = SshSecretRequest {
            kind: SshSecretKind::UserPassword {
                username: "git@example.com".to_owned(),
            },
            reply: PromptReply::new(sender),
        };
        let copy = request.clone();
        assert_eq!(copy, request);
        drop(request);
        assert!(!receiver.is_closed());
        drop(copy);
        assert!(receiver.is_closed());
    }

    #[test]
    fn describes_the_prompts_as_desktop_does() {
        let host = SshHostRequest {
            host: SshHostPrompt {
                host: "github.com".to_owned(),
                ip: "140.82.121.3".to_owned(),
                key_type: "ED25519".to_owned(),
                fingerprint: "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU".to_owned(),
            },
            reply: PromptReply::detached(),
        };
        assert_eq!(
            host.message(),
            "The authenticity of host 'github.com (140.82.121.3)' can't be established. ED25519 key fingerprint is SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU."
        );
        let passphrase = SshSecretKind::KeyPassphrase {
            key_path: "C:/Users/mona/.ssh/id_ed25519".to_owned(),
        };
        assert_eq!(
            passphrase.label(),
            "Enter passphrase for key 'C:/Users/mona/.ssh/id_ed25519':"
        );
        assert_eq!(passphrase.remember_label(), "Remember passphrase");
        let password = SshSecretKind::UserPassword {
            username: "git@example.com".to_owned(),
        };
        assert_eq!(password.label(), "Enter password for 'git@example.com':");
        assert_eq!(password.title(), "SSH User Password");
        let request = SshSecretRequest {
            kind: password,
            reply: PromptReply::detached(),
        };
        request.submit("secret".to_owned(), SecretRetention::Forget);
    }
}
