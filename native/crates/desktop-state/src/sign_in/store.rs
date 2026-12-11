use std::sync::Arc;

use desktop_github::{Account, AppUrlAction, OAuthCallback, OAuthState, parse_app_url};
use gpui_kit::{App, AppContext, Context, Entity, Global};

use super::{
    CallbackOutcome, CodeExchange, SignInFlow, SignInState,
    resolution::{authenticate_with_code, issued_now},
};
use crate::{AccountsStore, AppState, Popup};

pub struct SignInStore {
    accounts: Entity<AccountsStore>,
    flow: SignInFlow,
}

struct GlobalSignInStore(Entity<SignInStore>);

impl Global for GlobalSignInStore {}

fn show_sign_in_popup(cx: &mut App) {
    if let Some(state) = AppState::try_global(cx) {
        state.update(cx, |state, cx| state.show_popup(Popup::SignIn, cx));
    }
}

impl SignInStore {
    pub(crate) fn install(accounts: Entity<AccountsStore>, cx: &mut App) -> Entity<Self> {
        let store = cx.new(|_| Self {
            accounts,
            flow: SignInFlow::default(),
        });
        cx.set_global(GlobalSignInStore(store.clone()));
        store
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalSignInStore>().0.clone()
    }

    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalSignInStore>()
            .map(|global| global.0.clone())
    }

    pub const fn state(&self) -> Option<&SignInState> {
        self.flow.state()
    }

    pub fn show_dot_com_sign_in(cx: &mut App) {
        if let Some(store) = Self::try_global(cx) {
            store.update(cx, |store, cx| {
                store.flow.begin_dot_com();
                cx.notify();
            });
            show_sign_in_popup(cx);
        }
    }

    pub fn show_enterprise_sign_in(cx: &mut App) {
        if let Some(store) = Self::try_global(cx) {
            store.update(cx, |store, cx| {
                store.flow.begin_enterprise();
                cx.notify();
            });
            show_sign_in_popup(cx);
        }
    }

    pub fn show_sign_in_for_account(account: &Account, cx: &mut App) {
        if let Some(store) = Self::try_global(cx) {
            store.update(cx, |store, cx| store.begin_for_account(account, cx));
            show_sign_in_popup(cx);
        }
    }

    pub fn begin_dot_com(&mut self, cx: &mut Context<'_, Self>) {
        self.flow.begin_dot_com();
        cx.notify();
    }

    pub fn begin_for_account(&mut self, account: &Account, cx: &mut Context<'_, Self>) {
        self.flow
            .begin_for_endpoint(account.endpoint.clone(), Some(account.login.clone()));
        cx.notify();
    }

    pub fn begin_enterprise(&mut self, cx: &mut Context<'_, Self>) {
        self.flow.begin_enterprise();
        cx.notify();
    }

    pub fn set_endpoint(&mut self, address: &str, cx: &mut Context<'_, Self>) {
        self.flow.set_endpoint(address);
        cx.notify();
    }

    pub fn reset(&mut self, cx: &mut Context<'_, Self>) {
        self.flow.reset();
        cx.notify();
    }

    pub fn authenticate_with_browser(&mut self, cx: &mut Context<'_, Self>) {
        let environment = self.accounts.read(cx).environment().clone();
        let url = self
            .flow
            .start_browser_authentication(&environment.application, OAuthState::generate());
        if let Some(url) = url {
            environment.browser.open(&url, cx);
        }
        cx.notify();
    }

    pub fn handle_app_url(url: &str, cx: &mut App) {
        match parse_app_url(url) {
            AppUrlAction::OAuth(callback) => {
                if let Some(store) = Self::try_global(cx) {
                    store.update(cx, |store, cx| store.resolve_callback(&callback, cx));
                }
            }
            AppUrlAction::Unknown => log::warn!("Ignoring an unsupported application URL"),
        }
    }

    pub fn resolve_callback(&mut self, callback: &OAuthCallback, cx: &mut Context<'_, Self>) {
        match self.flow.callback(callback) {
            CallbackOutcome::Ignored => {}
            CallbackOutcome::Failed => cx.notify(),
            CallbackOutcome::Exchange(exchange) => self.exchange_code(exchange, cx),
        }
    }

    fn exchange_code(&self, exchange: CodeExchange, cx: &Context<'_, Self>) {
        let environment = self.accounts.read(cx).environment().clone();
        let accounts = self.accounts.clone();
        cx.spawn(async move |this, cx| {
            let http = Arc::clone(&environment.http);
            let application = environment.application;
            let state = exchange.state.clone();
            let authenticated = cx
                .background_spawn(async move {
                    authenticate_with_code(http.as_ref(), &application, &exchange, issued_now())
                })
                .await;
            let result = match authenticated {
                Ok((account, token)) => {
                    let added = accounts
                        .update(cx, |accounts, cx| accounts.add_account(account, token, cx));
                    added.await.map_err(|error| error.to_string())
                }
                Err(error) => Err(error),
            };
            this.update(cx, |this, cx| {
                this.flow.finish(&state, result);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
