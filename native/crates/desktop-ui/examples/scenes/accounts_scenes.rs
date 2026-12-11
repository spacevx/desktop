use std::sync::Arc;

use desktop_github::{
    Account, AccountEmail, DOT_COM_API_ENDPOINT, EmailVisibility, OAuthCallback, accounts_to_json,
    key_for_account,
};
use desktop_kit::tokens::accounts as metrics;
use desktop_state::{
    AccountsEnvironment, AccountsStore, AppState, MemorySecureStore, Popup, SecureStore, Services,
    SignInState, SignInStore,
};
use desktop_storage::preferences;
use desktop_ui::AccountsSettings;
use gpui_kit::{
    App, AppContext, Bounds, Context, SharedString, TitlebarOptions, WindowBounds, WindowOptions,
    size,
};

const SIGNED_IN_SCENE: &str = "accounts-settings-signed-in";
const SIGNED_OUT_SCENE: &str = "accounts-settings-signed-out";
const USERS_KEY: &str = "users";
const ENTERPRISE_ADDRESS: &str = "http://ghe.example.com";
const DENIED_DESCRIPTION: &str = "The user has denied your application access.";

fn account(login: &str, name: &str, endpoint: &str, id: i64) -> Account {
    Account {
        login: login.to_owned(),
        endpoint: endpoint.to_owned(),
        token: String::new(),
        emails: vec![AccountEmail {
            email: format!("{login}@example.com"),
            is_verified: true,
            is_primary: true,
            visibility: EmailVisibility::Public,
        }],
        avatar_url: String::new(),
        id,
        name: name.to_owned(),
        plan: None,
    }
}

fn fake_accounts() -> Vec<Account> {
    vec![
        account("monalisa", "Mona Lisa Octocat", DOT_COM_API_ENDPOINT, 1),
        account("hubot", "Hubot", "https://ghe.example.com/api/v3", 2),
    ]
}

fn seed_accounts(secure_store: &MemorySecureStore, cx: &App) {
    let accounts = fake_accounts();
    for account in &accounts {
        let stored = secure_store.set_item(&key_for_account(account), &account.login, "token");
        if let Err(error) = stored {
            log::error!("cannot seed the fake token: {error}");
        }
    }
    let users = accounts_to_json(&accounts);
    let saved = Services::get(cx)
        .storage
        .run(|database| preferences::set_string(database, USERS_KEY, &users));
    if let Err(error) = saved {
        log::error!("cannot seed the fake accounts: {error}");
    }
}

pub(crate) fn install(scene: &str, cx: &mut App) {
    let secure_store = MemorySecureStore::default();
    if scene == SIGNED_IN_SCENE {
        seed_accounts(&secure_store, cx);
    }
    let environment = AccountsEnvironment {
        secure_store: Arc::new(secure_store),
        ..AccountsEnvironment::offline()
    };
    AccountsStore::install(environment, cx);
}

fn fail_browser_authentication(store: &mut SignInStore, cx: &mut Context<'_, SignInStore>) {
    store.authenticate_with_browser(cx);
    let Some(SignInState::Authentication(step)) = store.state() else {
        return;
    };
    let Some(state) = step.oauth_state.clone() else {
        return;
    };
    let callback = OAuthCallback::Failed {
        error: "access_denied".to_owned(),
        description: Some(DENIED_DESCRIPTION.to_owned()),
        state,
    };
    store.resolve_callback(&callback, cx);
}

fn prepare(name: &str, store: &mut SignInStore, cx: &mut Context<'_, SignInStore>) {
    match name {
        "accounts-enterprise" => store.begin_enterprise(cx),
        "accounts-waiting" => {
            store.begin_dot_com(cx);
            store.authenticate_with_browser(cx);
        }
        "accounts-error" => {
            store.begin_enterprise(cx);
            store.set_endpoint(ENTERPRISE_ADDRESS, cx);
        }
        "accounts-browser-error" => {
            store.begin_dot_com(cx);
            fail_browser_authentication(store, cx);
        }
        "accounts-expected-login" => {
            let account = account("monalisa", "Mona Lisa", "https://ghe.example.com/api/v3", 1);
            store.begin_for_account(&account, cx);
        }
        _ => store.begin_dot_com(cx),
    }
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    if !name.starts_with("accounts-") {
        return false;
    }
    if name == SIGNED_IN_SCENE || name == SIGNED_OUT_SCENE {
        return true;
    }
    if let Some(store) = SignInStore::try_global(cx) {
        store.update(cx, |store, cx| prepare(name, store, cx));
        state.show_popup(Popup::SignIn, cx);
    }
    true
}

pub(crate) fn open_window(scene: &str, cx: &mut App) {
    if scene != SIGNED_IN_SCENE && scene != SIGNED_OUT_SCENE {
        desktop_ui::open_main_window(cx);
        return;
    }
    let bounds = Bounds::centered(
        None,
        size(
            metrics::PREFERENCES_WIDTH,
            metrics::PREFERENCES_PREVIEW_HEIGHT,
        ),
        cx,
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::new_static("Accounts")),
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    };
    let opened = gpui_kit::open_window(options, cx, |_, cx| cx.new(AccountsSettings::new));
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            log::error!("cannot open the accounts window: {error:#}");
        }
    })
    .detach();
}
