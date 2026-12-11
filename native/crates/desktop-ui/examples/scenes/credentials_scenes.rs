use desktop_git::SshHostPrompt;
use desktop_state::{
    AppState, CredentialPopup, GenericAuthenticationRequest, Popup, PromptReply, SshHostRequest,
    SshSecretKind, SshSecretRequest,
};
use gpui_kit::Context;

const REMOTE_URL: &str = "https://git.example.com/";
const KEY_PATH: &str = r"C:\Users\mona\.ssh\id_ed25519";

fn generic(username: Option<&str>) -> CredentialPopup {
    CredentialPopup::GenericAuthentication(GenericAuthenticationRequest {
        remote_url: REMOTE_URL.to_owned(),
        username: username.map(str::to_owned),
        reply: PromptReply::detached(),
    })
}

fn ssh_host() -> CredentialPopup {
    CredentialPopup::AddSshHost(SshHostRequest {
        host: SshHostPrompt {
            host: "github.com".to_owned(),
            ip: "140.82.121.3".to_owned(),
            key_type: "ED25519".to_owned(),
            fingerprint: "SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU".to_owned(),
        },
        reply: PromptReply::detached(),
    })
}

fn ssh_secret(kind: SshSecretKind) -> CredentialPopup {
    CredentialPopup::SshSecret(SshSecretRequest {
        kind,
        reply: PromptReply::detached(),
    })
}

fn popup(name: &str) -> Option<CredentialPopup> {
    let popup = match name {
        "credentials-generic" => generic(None),
        "credentials-generic-username" => generic(Some("mona")),
        "credentials-ssh-host" => ssh_host(),
        "credentials-ssh-passphrase" => ssh_secret(SshSecretKind::KeyPassphrase {
            key_path: KEY_PATH.to_owned(),
        }),
        "credentials-ssh-password" => ssh_secret(SshSecretKind::UserPassword {
            username: "git@git.example.com".to_owned(),
        }),
        "credentials-saml" => CredentialPopup::ReauthorizationRequired {
            organization: "desktop".to_owned(),
            endpoint: "https://api.github.com".to_owned(),
        },
        "credentials-workflow" => CredentialPopup::WorkflowPushRejected {
            rejected_path: ".github/workflows/ci.yml".to_owned(),
        },
        _ => return None,
    };
    Some(popup)
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    if !name.starts_with("credentials-") {
        return false;
    }
    if let Some(popup) = popup(name) {
        state.show_popup(Popup::Credentials(Box::new(popup)), cx);
    }
    true
}
