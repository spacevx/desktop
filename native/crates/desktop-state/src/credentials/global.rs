use std::sync::Arc;

use async_channel::Receiver;
use desktop_git::ExternalCredentialHelper;
use gpui_kit::{App, AppContext, Global, Subscription};

use super::{
    accounts::{AccountCredentials, AccountsSlot},
    popup::CredentialPopup,
    service::CredentialServices,
};
use crate::{AppState, Popup};

pub struct Credentials {
    accounts: AccountsSlot,
    external_helper: ExternalCredentialHelper,
    _repositories: Subscription,
}

impl Global for Credentials {}

fn show_prompt(popup: CredentialPopup, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        state.show_popup(Popup::Credentials(Box::new(popup)), cx);
    });
}

fn forward_prompts(prompts: Receiver<CredentialPopup>, cx: &App) {
    cx.spawn(async move |cx| {
        while let Ok(popup) = prompts.recv().await {
            cx.update(|cx| show_prompt(popup, cx));
        }
    })
    .detach();
}

impl Credentials {
    pub fn install(services: CredentialServices, cx: &mut App) {
        let CredentialServices {
            server,
            prompts,
            accounts,
            repositories,
            external_helper,
        } = services;
        cx.background_spawn(async move {
            if let Err(error) = server.serve().await {
                log::error!("The trampoline server stopped: {error}");
            }
        })
        .detach();
        let app_state = AppState::global(cx);
        repositories.replace(app_state.read(cx).repositories());
        let subscription = cx.observe(&app_state, move |state, cx| {
            repositories.replace(state.read(cx).repositories());
        });
        forward_prompts(prompts, cx);
        cx.set_global(Self {
            accounts,
            external_helper,
            _repositories: subscription,
        });
    }

    pub fn try_global(cx: &App) -> Option<&Self> {
        cx.try_global::<Self>()
    }

    pub fn install_accounts(&self, accounts: Arc<dyn AccountCredentials>) {
        self.accounts.install(accounts);
    }

    pub const fn external_credential_helper(&self) -> &ExternalCredentialHelper {
        &self.external_helper
    }
}
