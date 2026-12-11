mod branches;
mod compare;
mod integrations;
mod merge;
mod rebase;
mod stash;
mod worktrees;

use desktop_state::{AppState, Foldout, Popup, PreferencesTab, RepositorySection, RepositoryState};
use gpui_kit::{App, Context, KeyBinding};

use super::{availability::MenuContext, definition};
use crate::actions::{
    AddLocalRepository, CloneRepository, Command, ContactSupport, Fetch, GoToCommitMessage,
    MenuAction, NewRepository, Pull, Push, Quit, RemoveRepository, ReportIssue, ShowBranchesList,
    ShowChanges, ShowHistory, ShowInExplorer, ShowKeyboardShortcuts, ShowPreferences,
    ShowRepositoryList, ShowUserGuides, ToggleChangesFilter, ToggleFullScreen,
};

const REPORT_ISSUE_URL: &str = "https://github.com/desktop/desktop/issues/new/choose";
const CONTACT_SUPPORT_URL: &str = concat!(
    "https://github.com/contact?from_desktop_app=1&app_version=",
    env!("CARGO_PKG_VERSION")
);
const USER_GUIDES_URL: &str = "https://docs.github.com/en/desktop";
const KEYBOARD_SHORTCUTS_URL: &str = "https://docs.github.com/en/desktop/installing-and-configuring-github-desktop/overview/keyboard-shortcuts";

type NetworkOperation = fn(&mut RepositoryState, &mut Context<'_, RepositoryState>);

pub(crate) fn is_enabled(command: Command, cx: &App) -> bool {
    definition::item_for(command)
        .is_some_and(|item| MenuContext::read(&[], cx).allows(item.rule, command))
}

fn on<A: MenuAction>(cx: &mut App, handler: fn(&mut App)) {
    cx.on_action(move |_: &A, cx: &mut App| {
        if is_enabled(A::COMMAND, cx) {
            handler(cx);
        }
    });
}

fn show_popup(popup: Popup, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| state.show_popup(popup, cx));
}

fn toggle_foldout(foldout: Foldout, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| state.toggle_foldout(foldout, cx));
}

fn select_section(section: RepositorySection, cx: &mut App) {
    let app_state = AppState::global(cx);
    let repository = app_state.update(cx, |state, cx| {
        if let Some(foldout) = state.foldout() {
            state.close_foldout(foldout, cx);
        }
        state.selected_repository().cloned()
    });
    if let Some(repository) = repository {
        repository.update(cx, |repository, cx| repository.select_section(section, cx));
    }
}

fn go_to_commit_message(cx: &mut App) {
    let app_state = AppState::global(cx);
    let repository = app_state.update(cx, |state, cx| {
        if let Some(foldout) = state.foldout() {
            state.close_foldout(foldout, cx);
        }
        state.selected_repository().cloned()
    });
    if let Some(repository) = repository {
        repository.update(cx, RepositoryState::focus_commit_message);
    }
}

fn show_in_explorer(cx: &mut App) {
    let path = AppState::global(cx)
        .read(cx)
        .selected_repository()
        .map(|repository| {
            repository
                .read(cx)
                .repository()
                .path
                .as_path()
                .to_path_buf()
        });
    if let Some(path) = path {
        cx.open_with_system(&path);
    }
}

fn run_network_operation(operation: NetworkOperation, cx: &mut App) {
    let repository = AppState::global(cx).read(cx).selected_repository().cloned();
    if let Some(repository) = repository {
        repository.update(cx, operation);
    }
}

fn confirm_repository_removal(cx: &mut App) {
    let selected = AppState::global(cx).read(cx).selected_repository().cloned();
    if let Some(selected) = selected {
        let repository = selected.read(cx).repository().clone();
        AppState::global(cx).update(cx, |state, cx| {
            state.request_remove_repository(repository, cx);
        });
    }
}

fn toggle_full_screen(cx: &mut App) {
    cx.defer(|cx| {
        let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
            return;
        };
        if let Err(error) = window.update(cx, |_, window, _| window.toggle_fullscreen()) {
            log::error!("Could not toggle full screen: {error:#}");
        }
    });
}

fn bind_accelerators(cx: &mut App) {
    let bindings: Vec<KeyBinding> = definition::items()
        .filter(|item| !item.command.is_forwarded())
        .filter_map(|item| {
            let keystroke = item.accelerator?.keystroke();
            KeyBinding::load(&keystroke, item.command.action(), None, false, None, cx)
                .inspect_err(|error| log::error!("Could not bind {keystroke}: {error}"))
                .ok()
        })
        .collect();
    cx.bind_keys(bindings);
}

fn register_application_commands(cx: &mut App) {
    on::<NewRepository>(cx, |cx| {
        show_popup(Popup::CreateRepository { path: None }, cx);
    });
    on::<AddLocalRepository>(cx, |cx| {
        show_popup(Popup::AddExistingRepository { path: None }, cx);
    });
    on::<CloneRepository>(cx, |cx| {
        show_popup(Popup::CloneRepository { url: None }, cx);
    });
    on::<ShowPreferences>(cx, |cx| {
        show_popup(Popup::Preferences(PreferencesTab::default()), cx);
    });
    on::<Quit>(cx, |cx| cx.quit());
    on::<ToggleFullScreen>(cx, toggle_full_screen);
    on::<ReportIssue>(cx, |cx| cx.open_url(REPORT_ISSUE_URL));
    on::<ContactSupport>(cx, |cx| cx.open_url(CONTACT_SUPPORT_URL));
    on::<ShowUserGuides>(cx, |cx| cx.open_url(USER_GUIDES_URL));
    on::<ShowKeyboardShortcuts>(cx, |cx| cx.open_url(KEYBOARD_SHORTCUTS_URL));
}

fn register_repository_commands(cx: &mut App) {
    on::<ShowChanges>(cx, |cx| select_section(RepositorySection::Changes, cx));
    on::<ShowHistory>(cx, |cx| select_section(RepositorySection::History, cx));
    on::<ShowRepositoryList>(cx, |cx| toggle_foldout(Foldout::Repository, cx));
    on::<ShowBranchesList>(cx, |cx| toggle_foldout(Foldout::Branch, cx));
    on::<Push>(cx, |cx| run_network_operation(RepositoryState::push, cx));
    on::<Pull>(cx, |cx| run_network_operation(RepositoryState::pull, cx));
    on::<Fetch>(cx, |cx| run_network_operation(RepositoryState::fetch, cx));
    on::<RemoveRepository>(cx, confirm_repository_removal);
    on::<GoToCommitMessage>(cx, go_to_commit_message);
    on::<ShowInExplorer>(cx, show_in_explorer);
    on::<ToggleChangesFilter>(cx, |cx| {
        AppState::global(cx).update(cx, AppState::toggle_changes_filter);
    });
    stash::register(cx);
    worktrees::register(cx);
    branches::register(cx);
    merge::register(cx);
    compare::register(cx);
    rebase::register(cx);
    integrations::register(cx);
}

pub(crate) fn init(cx: &mut App) {
    bind_accelerators(cx);
    register_application_commands(cx);
    register_repository_commands(cx);
}
