use std::{collections::HashMap, sync::Arc};

use desktop_github::{Account, FetchedUser, GitHubError, OAuthToken, can_access_repository};
use gpui_kit::{App, AppContext, Context, Entity, Global, Image, Task};

use super::{
    AccountsEnvironment,
    avatars::load_avatar,
    find_account,
    persistence::{
        LoadedAccounts, delete_token, load_accounts, save_accounts, save_endpoint_version,
        store_token, with_account, without_account,
    },
};
use crate::{AppState, Services, SignInStore, StateError, Storage};

const SAVE_FAILED: &str = "Unable to save GitHub credentials in secure storage.";
const REMOVE_FAILED: &str = "Unable to remove GitHub credentials from secure storage.";

enum AvatarState {
    Loading,
    Loaded(Arc<Image>),
    Failed,
}

pub struct AccountsStore {
    environment: AccountsEnvironment,
    storage: Storage,
    accounts: Vec<Account>,
    is_loaded: bool,
    avatars: HashMap<String, AvatarState>,
}

struct GlobalAccountsStore(Entity<AccountsStore>);

impl Global for GlobalAccountsStore {}

fn report(message: impl Into<String>, cx: &mut App) {
    let error = StateError::Message(message.into());
    match AppState::try_global(cx) {
        Some(state) => state.update(cx, |state, cx| state.report_error(error, cx)),
        None => log::error!("{error}"),
    }
}

impl AccountsStore {
    pub fn install(environment: AccountsEnvironment, cx: &mut App) -> Entity<Self> {
        let storage = Services::get(cx).storage;
        let store = cx.new(|cx| {
            let store = Self {
                environment,
                storage,
                accounts: Vec::new(),
                is_loaded: false,
                avatars: HashMap::new(),
            };
            store.load(cx);
            store
        });
        cx.set_global(GlobalAccountsStore(store.clone()));
        SignInStore::install(store.clone(), cx);
        store
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalAccountsStore>().0.clone()
    }

    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalAccountsStore>()
            .map(|global| global.0.clone())
    }

    pub const fn environment(&self) -> &AccountsEnvironment {
        &self.environment
    }

    pub fn accounts(&self) -> &[Account] {
        &self.accounts
    }

    pub const fn is_loaded(&self) -> bool {
        self.is_loaded
    }

    pub fn account_for_endpoint(&self, endpoint: &str) -> Option<&Account> {
        find_account::account_for_endpoint(&self.accounts, endpoint)
    }

    pub fn find_account_for_remote_url(&self, url: String, cx: &App) -> Task<Option<Account>> {
        let accounts = self.accounts.clone();
        let http = Arc::clone(&self.environment.http);
        cx.background_spawn(async move {
            find_account::find_account_for_remote_url(
                &url,
                &accounts,
                &mut |account, owner, name| {
                    can_access_repository(http.as_ref(), account, owner, name)
                },
            )
        })
    }

    pub fn avatar(&self, account: &Account) -> Option<Arc<Image>> {
        match self.avatars.get(&account.avatar_url)? {
            AvatarState::Loaded(image) => Some(Arc::clone(image)),
            AvatarState::Loading | AvatarState::Failed => None,
        }
    }

    fn load(&self, cx: &Context<'_, Self>) {
        let storage = self.storage.clone();
        let secure_store = Arc::clone(&self.environment.secure_store);
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move { load_accounts(&storage, secure_store.as_ref()) })
                .await;
            this.update(cx, |this, cx| this.apply_loaded(loaded, cx))
                .ok();
        })
        .detach();
    }

    fn apply_loaded(
        &mut self,
        loaded: Result<LoadedAccounts, StateError>,
        cx: &mut Context<'_, Self>,
    ) {
        match loaded {
            Ok(loaded) => {
                let added = std::mem::take(&mut self.accounts);
                self.accounts = added
                    .into_iter()
                    .fold(loaded.accounts, |accounts, account| {
                        with_account(&accounts, account)
                    });
                if loaded.is_save_needed {
                    self.save(cx);
                }
                for failure in loaded.failures {
                    report(failure.to_string(), cx);
                }
            }
            Err(error) => {
                log::error!("Could not load the accounts: {error}");
                report(error.to_string(), cx);
            }
        }
        self.is_loaded = true;
        self.load_avatars(cx);
        self.refresh(cx);
        cx.notify();
    }

    fn save(&self, cx: &Context<'_, Self>) {
        let storage = self.storage.clone();
        let accounts = self.accounts.clone();
        cx.background_spawn(async move {
            if let Err(error) = save_accounts(&storage, &accounts) {
                log::error!("Could not save the accounts: {error}");
            }
        })
        .detach();
    }

    pub fn refresh(&self, cx: &Context<'_, Self>) {
        for account in self.accounts.iter().filter(|account| account.has_token()) {
            let http = Arc::clone(&self.environment.http);
            let account = account.clone();
            cx.spawn(async move |this, cx| {
                let key = account.key();
                let fetched = cx
                    .background_spawn(async move {
                        desktop_github::fetch_user(http.as_ref(), &account.endpoint, &account.token)
                    })
                    .await;
                this.update(cx, |this, cx| this.apply_refresh(&key, fetched, cx))
                    .ok();
            })
            .detach();
        }
    }

    fn apply_refresh(
        &mut self,
        key: &str,
        fetched: Result<FetchedUser, GitHubError>,
        cx: &mut Context<'_, Self>,
    ) {
        let fetched = match fetched {
            Ok(fetched) => fetched,
            Err(error) => {
                log::warn!("Error refreshing account: {error}");
                return;
            }
        };
        let Some(current) = self.accounts.iter().find(|account| account.key() == key) else {
            return;
        };
        let updated = fetched.account.with_token(current.token.clone());
        self.accounts = self
            .accounts
            .iter()
            .map(|account| {
                if account.key() == key {
                    updated.clone()
                } else {
                    account.clone()
                }
            })
            .collect();
        if let Some(version) = fetched.enterprise_version {
            self.remember_endpoint_version(updated.endpoint.clone(), version, cx);
        }
        self.save(cx);
        self.load_avatars(cx);
        cx.notify();
    }

    fn remember_endpoint_version(&self, endpoint: String, version: String, cx: &Context<'_, Self>) {
        let storage = self.storage.clone();
        cx.background_spawn(async move {
            if let Err(error) = save_endpoint_version(&storage, &endpoint, &version) {
                log::error!("Could not save the version of {endpoint}: {error}");
            }
        })
        .detach();
    }

    pub fn add_account(
        &mut self,
        account: Account,
        token: OAuthToken,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Account, StateError>> {
        let secure_store = Arc::clone(&self.environment.secure_store);
        let signed_in = account.with_token(token.access_token.clone());
        cx.spawn(async move |this, cx| {
            let stored = signed_in.clone();
            let saved = cx
                .background_spawn(
                    async move { store_token(secure_store.as_ref(), &stored, &token) },
                )
                .await;
            if let Err(error) = saved {
                log::error!("{SAVE_FAILED} {error}");
                cx.update(|cx| report(SAVE_FAILED, cx));
                return Err(StateError::Message(SAVE_FAILED.to_owned()));
            }
            let account = signed_in.clone();
            this.update(cx, |this, cx| {
                this.accounts = with_account(&this.accounts, account);
                this.save(cx);
                this.load_avatars(cx);
                cx.notify();
            })
            .map_err(|_| StateError::Message(SAVE_FAILED.to_owned()))?;
            Ok(signed_in)
        })
    }

    pub fn remove_account(&mut self, account: &Account, cx: &mut Context<'_, Self>) {
        self.accounts = without_account(&self.accounts, account);
        self.save(cx);
        cx.notify();
        let secure_store = Arc::clone(&self.environment.secure_store);
        let account = account.clone();
        cx.spawn(async move |_, cx| {
            let deleted = cx
                .background_spawn(async move { delete_token(secure_store.as_ref(), &account) })
                .await;
            if let Err(error) = deleted {
                log::error!("{REMOVE_FAILED} {error}");
                cx.update(|cx| report(REMOVE_FAILED, cx));
            }
        })
        .detach();
    }

    fn load_avatars(&mut self, cx: &Context<'_, Self>) {
        let missing: Vec<String> = self
            .accounts
            .iter()
            .map(|account| account.avatar_url.clone())
            .filter(|url| !url.is_empty() && !self.avatars.contains_key(url))
            .collect();
        for url in missing {
            self.avatars.insert(url.clone(), AvatarState::Loading);
            let http = Arc::clone(&self.environment.http);
            cx.spawn(async move |this, cx| {
                let source = url.clone();
                let image = cx
                    .background_spawn(async move { load_avatar(http.as_ref(), &source) })
                    .await;
                this.update(cx, |this, cx| {
                    let state = match image {
                        Ok(image) => AvatarState::Loaded(image),
                        Err(error) => {
                            log::warn!("Could not load the avatar: {error}");
                            AvatarState::Failed
                        }
                    };
                    this.avatars.insert(url, state);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }
}
