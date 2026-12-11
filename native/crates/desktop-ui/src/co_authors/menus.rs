use desktop_state::RepositoryState;
use desktop_win::context_menu::{self, Availability, CheckState, Entry, MenuOwner};
use gpui_kit::{App, Entity, Window};

const PUSH_AFTER_COMMIT: &str = "Push after committing";
const BYPASS_HOOKS: &str = "Bypass Commit hooks";
const SIGN_OFF: &str = "Add Signed-off-by trailer";
const ALLOW_EMPTY: &str = "Allow empty commit";
const ADD_CO_AUTHORS: &str = "Add co-authors";
const REMOVE_CO_AUTHORS: &str = "Remove co-authors";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OptionsSurface {
    Changes,
    Squash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction {
    ToggleHooks,
    ToggleCoAuthors,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CoAuthorToggle {
    pub(crate) is_shown: bool,
    pub(crate) is_enabled: bool,
}

pub(crate) const fn toggle_label(toggle: CoAuthorToggle) -> &'static str {
    if toggle.is_shown {
        REMOVE_CO_AUTHORS
    } else {
        ADD_CO_AUTHORS
    }
}

const fn availability(is_enabled: bool) -> Availability {
    if is_enabled {
        Availability::Enabled
    } else {
        Availability::Disabled
    }
}

const fn check_state(is_checked: bool) -> CheckState {
    if is_checked {
        CheckState::Checked
    } else {
        CheckState::Unchecked
    }
}

fn unavailable_option(label: &str) -> (Entry, Option<MenuAction>) {
    (
        Entry::Checkbox {
            label: label.to_owned(),
            availability: Availability::Disabled,
            state: CheckState::Unchecked,
        },
        None,
    )
}

fn options_entries(
    state: &RepositoryState,
    surface: OptionsSurface,
) -> Vec<(Entry, Option<MenuAction>)> {
    let is_idle = !state.is_committing();
    let bypass = (
        Entry::Checkbox {
            label: BYPASS_HOOKS.to_owned(),
            availability: availability(is_idle),
            state: check_state(state.commit_options().is_skipping_hooks()),
        },
        Some(MenuAction::ToggleHooks),
    );
    match surface {
        OptionsSurface::Changes => vec![
            unavailable_option(PUSH_AFTER_COMMIT),
            bypass,
            unavailable_option(SIGN_OFF),
            unavailable_option(ALLOW_EMPTY),
        ],
        OptionsSurface::Squash => vec![bypass, unavailable_option(SIGN_OFF)],
    }
}

fn show(
    entries: Vec<(Entry, Option<MenuAction>)>,
    perform: impl FnOnce(MenuAction, &mut App) + 'static,
    window: &Window,
    cx: &mut App,
) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the commit options menu: {error}");
            return;
        }
    };
    let (native, actions): (Vec<Entry>, Vec<Option<MenuAction>>) = entries.into_iter().unzip();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the commit options menu: {error}");
                return;
            }
        };
        if let Some(action) = chosen.and_then(|index| actions.get(index).copied().flatten()) {
            cx.update(|cx| perform(action, cx));
        }
    })
    .detach();
}

pub(crate) fn open_options_menu(
    repository: &Entity<RepositoryState>,
    surface: OptionsSurface,
    window: &Window,
    cx: &mut App,
) {
    let state = repository.read(cx);
    if state.is_committing() {
        return;
    }
    let entries = options_entries(state, surface);
    let repository = repository.clone();
    let perform = move |action: MenuAction, cx: &mut App| match action {
        MenuAction::ToggleHooks => {
            repository.update(cx, RepositoryState::toggle_skip_commit_hooks);
        }
        MenuAction::ToggleCoAuthors => {}
    };
    show(entries, perform, window, cx);
}

pub(crate) fn open_co_authors_menu(
    toggle: CoAuthorToggle,
    on_toggle: impl FnOnce(&mut App) + 'static,
    window: &Window,
    cx: &mut App,
) {
    let entry = Entry::Item {
        label: toggle_label(toggle).to_owned(),
        availability: availability(toggle.is_enabled),
    };
    let perform = move |action: MenuAction, cx: &mut App| match action {
        MenuAction::ToggleCoAuthors => on_toggle(cx),
        MenuAction::ToggleHooks => {}
    };
    show(
        vec![(entry, Some(MenuAction::ToggleCoAuthors))],
        perform,
        window,
        cx,
    );
}
