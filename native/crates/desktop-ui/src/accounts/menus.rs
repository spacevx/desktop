use desktop_github::Account;
use desktop_state::{AccountsStore, SignInStore};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AddAccountChoice {
    DotCom,
    Enterprise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccountAction {
    ManageRepositories,
    SignOut,
}

fn item(label: &str, availability: Availability) -> Entry {
    Entry::Item {
        label: label.to_owned(),
        availability,
    }
}

fn show<T: Copy + 'static>(
    entries: Vec<(Entry, Option<T>)>,
    window: &Window,
    cx: &App,
    perform: impl FnOnce(T, &mut App) + 'static,
) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the accounts menu: {error}");
            return;
        }
    };
    let native: Vec<Entry> = entries.iter().map(|(entry, _)| entry.clone()).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the accounts menu: {error}");
                return;
            }
        };
        let action = chosen
            .and_then(|index| entries.get(index))
            .and_then(|(_, action)| *action);
        if let Some(action) = action {
            cx.update(|cx| perform(action, cx));
        }
    })
    .detach();
}

pub(super) fn show_add_account_menu(window: &Window, cx: &App) {
    let entries = vec![
        (
            item("GitHub.com", Availability::Enabled),
            Some(AddAccountChoice::DotCom),
        ),
        (
            item("GitHub Enterprise", Availability::Enabled),
            Some(AddAccountChoice::Enterprise),
        ),
    ];
    show(entries, window, cx, |choice, cx| match choice {
        AddAccountChoice::DotCom => SignInStore::show_dot_com_sign_in(cx),
        AddAccountChoice::Enterprise => SignInStore::show_enterprise_sign_in(cx),
    });
}

pub(super) fn show_account_menu(account: Account, window: &Window, cx: &App) {
    let entries = vec![
        (
            item("Manage repositories…", Availability::Disabled),
            Some(AccountAction::ManageRepositories),
        ),
        (Entry::Separator, None),
        (
            item("Sign out", Availability::Enabled),
            Some(AccountAction::SignOut),
        ),
    ];
    show(entries, window, cx, move |action, cx| match action {
        AccountAction::ManageRepositories => {}
        AccountAction::SignOut => {
            if let Some(store) = AccountsStore::try_global(cx) {
                store.update(cx, |store, cx| store.remove_account(&account, cx));
            }
        }
    });
}
