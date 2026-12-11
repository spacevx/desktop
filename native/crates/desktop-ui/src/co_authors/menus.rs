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
enum MenuToggle {
    PushAfterCommit,
    Hooks,
    SignOff,
    AllowEmpty,
    CoAuthors,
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

fn option(
    label: &str,
    availability: Availability,
    state: CheckState,
    action: MenuToggle,
) -> (Entry, Option<MenuToggle>) {
    (
        Entry::Checkbox {
            label: label.to_owned(),
            availability,
            state,
        },
        Some(action),
    )
}

fn options_entries(
    state: &RepositoryState,
    surface: OptionsSurface,
) -> Vec<(Entry, Option<MenuToggle>)> {
    let is_idle = !state.is_committing();
    let options = state.commit_options();
    let bypass = option(
        BYPASS_HOOKS,
        availability(is_idle),
        check_state(options.is_skipping_hooks()),
        MenuToggle::Hooks,
    );
    let sign_off = option(
        SIGN_OFF,
        availability(is_idle),
        check_state(options.is_signing_off()),
        MenuToggle::SignOff,
    );
    match surface {
        OptionsSurface::Changes => vec![
            option(
                PUSH_AFTER_COMMIT,
                availability(state.can_push_after_commit()),
                check_state(options.is_pushing_after_commit()),
                MenuToggle::PushAfterCommit,
            ),
            bypass,
            sign_off,
            option(
                ALLOW_EMPTY,
                availability(is_idle),
                check_state(options.is_allowing_empty()),
                MenuToggle::AllowEmpty,
            ),
        ],
        OptionsSurface::Squash => vec![bypass, sign_off],
    }
}

fn show(
    entries: Vec<(Entry, Option<MenuToggle>)>,
    perform: impl FnOnce(MenuToggle, &mut App) + 'static,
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
    let (native, actions): (Vec<Entry>, Vec<Option<MenuToggle>>) = entries.into_iter().unzip();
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
    let perform = move |action: MenuToggle, cx: &mut App| match action {
        MenuToggle::PushAfterCommit => {
            repository.update(cx, RepositoryState::toggle_push_after_commit);
        }
        MenuToggle::Hooks => {
            repository.update(cx, RepositoryState::toggle_skip_commit_hooks);
        }
        MenuToggle::SignOff => {
            repository.update(cx, RepositoryState::toggle_sign_off);
        }
        MenuToggle::AllowEmpty => {
            repository.update(cx, RepositoryState::toggle_allow_empty_commit);
        }
        MenuToggle::CoAuthors => {}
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
    let perform = move |action: MenuToggle, cx: &mut App| match action {
        MenuToggle::CoAuthors => on_toggle(cx),
        MenuToggle::PushAfterCommit
        | MenuToggle::Hooks
        | MenuToggle::SignOff
        | MenuToggle::AllowEmpty => {}
    };
    show(
        vec![(entry, Some(MenuToggle::CoAuthors))],
        perform,
        window,
        cx,
    );
}
