mod add_ssh_host;
mod generic_git_auth;
mod reauthorization;
mod ssh_secret;

use desktop_state::{CredentialPopup, Popup};
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

use self::{
    add_ssh_host::AddSshHostDialog,
    generic_git_auth::GenericGitAuthDialog,
    reauthorization::{Reauthorization, ReauthorizationDialog},
    ssh_secret::SshSecretDialog,
};
use crate::popups::{PopupLayer, focus_default, mark_closed};

pub(crate) enum CredentialPopupView {
    GenericAuthentication(Entity<GenericGitAuthDialog>),
    AddSshHost(Entity<AddSshHostDialog>),
    SshSecret(Entity<SshSecretDialog>),
    Reauthorization(Entity<ReauthorizationDialog>),
}

impl CredentialPopupView {
    pub(crate) fn new(
        popup: &CredentialPopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        let shown = Popup::Credentials(Box::new(popup.clone()));
        match popup.clone() {
            CredentialPopup::GenericAuthentication(request) => Self::GenericAuthentication(
                cx.new(|cx| GenericGitAuthDialog::new(shown, request, window, cx)),
            ),
            CredentialPopup::AddSshHost(request) => {
                Self::AddSshHost(cx.new(|cx| AddSshHostDialog::new(shown, request, cx)))
            }
            CredentialPopup::SshSecret(request) => {
                Self::SshSecret(cx.new(|cx| SshSecretDialog::new(shown, request, window, cx)))
            }
            CredentialPopup::ReauthorizationRequired { organization, .. } => {
                let reauthorization = Reauthorization::Organization(organization);
                Self::Reauthorization(
                    cx.new(|cx| ReauthorizationDialog::new(shown, reauthorization, cx)),
                )
            }
            CredentialPopup::WorkflowPushRejected { rejected_path } => {
                let reauthorization = Reauthorization::Workflow(rejected_path);
                Self::Reauthorization(
                    cx.new(|cx| ReauthorizationDialog::new(shown, reauthorization, cx)),
                )
            }
        }
    }

    pub(crate) fn element(&self) -> AnyElement {
        match self {
            Self::GenericAuthentication(view) => view.clone().into_any_element(),
            Self::AddSshHost(view) => view.clone().into_any_element(),
            Self::SshSecret(view) => view.clone().into_any_element(),
            Self::Reauthorization(view) => view.clone().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::GenericAuthentication(view) => focus_default(view, window, cx),
            Self::AddSshHost(view) => focus_default(view, window, cx),
            Self::SshSecret(view) => focus_default(view, window, cx),
            Self::Reauthorization(view) => focus_default(view, window, cx),
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::GenericAuthentication(view) => mark_closed(view, cx),
            Self::AddSshHost(view) => mark_closed(view, cx),
            Self::SshSecret(view) => mark_closed(view, cx),
            Self::Reauthorization(view) => mark_closed(view, cx),
        }
    }
}
