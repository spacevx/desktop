mod accounts_scenes;
mod branches_scenes;
mod changes;
mod cherry_pick_scenes;
mod coauthors_scenes;
mod commits_scenes;
mod compare_scenes;
mod credentials_scenes;
mod diff_options_scenes;
mod diff_scenes;
mod filter_scenes;
mod fixture;
mod highlight_scenes;
mod history_scenes;
mod hooks_scenes;
mod image_scenes;
mod integrations_scenes;
mod merge_scenes;
mod preferences_scenes;
mod rebase_scenes;
mod recent_scenes;
mod release_scenes;
mod squash_scenes;
mod stash_scenes;
mod worktrees_scenes;

use std::{env, path::PathBuf, time::Duration};

use anyhow::Result;
use desktop_kit::{Appearance, Assets, Theme};
use desktop_models::CloneOptions;
use desktop_state::{
    AppState, Foldout, Popup, RepositorySection, Services, StateError, Storage, add_repositories,
    remember_default_directory,
};
use desktop_storage::Database;
use fixture::Fixture;
use futures_lite::future::block_on;
use gpui_kit::{
    App, Capslock, Context, Keystroke, Modifiers, ModifiersChangedEvent, OperatingSystem,
    PlatformInput, Window,
};

const SCENE_VARIABLE: &str = "DESKTOP_SCENE";
const THEME_VARIABLE: &str = "DESKTOP_THEME";
const KEYSTROKES_VARIABLE: &str = "DESKTOP_KEYSTROKES";
const KEYSTROKES_DELAY: Duration = Duration::from_millis(1500);
const ALT_TAP: &str = "alt";
const BLANK_SCENE: &str = "blank";
const CLEAN_REPOSITORY: &str = "clean-notes";
const DIVERGED_REPOSITORY: &str = "sync-notes";
const CLONING_SCENE: &str = "cloning";
const ADD_PREFILLED_SCENE: &str = "add-prefilled";
const ADD_BARE_SCENE: &str = "add-bare";
const BARE_REPOSITORY: &str = "origin.git";
const CLONED_DIRECTORY: &str = "cloned-origin";
const SAMPLE_ERROR: &str = "fatal: unable to access 'https://example.com/desktop.git/': Could not resolve host: example.com";
const LONG_ERROR: &str = "error: Your local changes to the following files would be overwritten by merge:\n\tREADME.md\n\tsrc/main.rs\n\tcrates/desktop-ui/src/changes/a_rather_long_module_name/another_long_directory/yet_another_directory_that_keeps_going/file.rs\nPlease commit your changes or stash them before you merge.\n\nhint: Updates were rejected because the tip of your current branch is behind its remote counterpart. Integrate the remote changes (e.g. 'git pull ...') before pushing again. See the 'Note about fast-forwards' in 'git push --help' for details.\n\nAborting\n  indented line one\n    indented line two\nAn_unbroken_token_that_is_far_too_long_to_fit_on_one_line_of_the_dialog_and_therefore_has_to_wrap_somewhere_in_the_middle_of_itself_0123456789";

struct CloneRequest {
    url: String,
    path: PathBuf,
}

struct Requests {
    clone: Option<CloneRequest>,
    add: Option<PathBuf>,
}

fn appearance() -> Appearance {
    match env::var(THEME_VARIABLE).as_deref() {
        Ok("dark") => Appearance::Dark,
        _ => Appearance::Light,
    }
}

fn services(fixture: &Fixture, scene: &str) -> Result<Services> {
    let storage = Storage::new(Database::open_in_memory()?);
    remember_default_directory(&storage, &fixture.root)?;
    if scene != BLANK_SCENE && scene != ADD_PREFILLED_SCENE {
        block_on(add_repositories(
            &fixture.git,
            &storage,
            &fixture.repositories,
        ))?;
    }
    Ok(Services {
        git: hooks_scenes::scene_git(&fixture.git, scene),
        storage,
    })
}

fn select_repository_named(state: &mut AppState, name: &str, cx: &mut Context<'_, AppState>) {
    let found = state
        .repositories()
        .iter()
        .find(|repository| repository.name() == name);
    if let Some(id) = found.map(|repository| repository.id) {
        state.select_repository(id, cx);
    }
}

fn clone_request(fixture: &Fixture, scene: &str) -> Result<Option<CloneRequest>> {
    if scene != CLONING_SCENE {
        return Ok(None);
    }
    Ok(Some(CloneRequest {
        url: fixture.slow_origin_url()?,
        path: fixture.root.join(CLONED_DIRECTORY),
    }))
}

fn add_request(fixture: &Fixture, scene: &str) -> Option<PathBuf> {
    match scene {
        ADD_PREFILLED_SCENE => fixture.repositories.last().cloned(),
        ADD_BARE_SCENE => Some(fixture.root.join(BARE_REPOSITORY)),
        _ => None,
    }
}

fn apply_feature_scene(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) {
    let is_applied = history_scenes::apply(name, state, cx)
        || diff_options_scenes::apply(name, state, cx)
        || image_scenes::apply(name, state, cx)
        || stash_scenes::apply(name, state, cx)
        || filter_scenes::apply(name, state, cx)
        || highlight_scenes::apply(name, state, cx)
        || branches_scenes::apply(name, state, cx)
        || merge_scenes::apply(name, state, cx)
        || commits_scenes::apply(name, state, cx)
        || worktrees_scenes::apply(name, state, cx)
        || hooks_scenes::apply(name, state, cx)
        || rebase_scenes::apply(name, state, cx)
        || cherry_pick_scenes::apply(name, state, cx)
        || squash_scenes::apply(name, state, cx)
        || compare_scenes::apply(name, state, cx)
        || recent_scenes::apply(name, state, cx)
        || coauthors_scenes::apply(name, state, cx)
        || integrations_scenes::apply(name, state, cx)
        || release_scenes::apply(name, state, cx)
        || credentials_scenes::apply(name, state, cx)
        || accounts_scenes::apply(name, state, cx)
        || preferences_scenes::apply(name, state, cx);
    if !is_applied {
        diff_scenes::apply(name, state, cx);
    }
}

fn apply_scene(scene: &str, requests: Requests, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        select_repository_named(state, "desktop-fixture", cx);
        if let Some(clone) = requests.clone {
            state.clone_repository(clone.url, clone.path, CloneOptions::default(), cx);
        }
        if let Some(path) = requests.add {
            state.show_popup(Popup::AddExistingRepository { path: Some(path) }, cx);
        }
        match scene {
            "clean" => select_repository_named(state, CLEAN_REPOSITORY, cx),
            "sync" => select_repository_named(state, DIVERGED_REPOSITORY, cx),
            "repository-foldout" => state.show_foldout(Foldout::Repository, cx),
            "branch-foldout" => state.show_foldout(Foldout::Branch, cx),
            "app-menu" => state.show_foldout(Foldout::AppMenu, cx),
            "add" => state.show_popup(Popup::AddExistingRepository { path: None }, cx),
            "create" => state.show_popup(Popup::CreateRepository { path: None }, cx),
            "clone" => state.show_popup(Popup::CloneRepository { url: None }, cx),
            "error" => state.report_error(StateError::Message(SAMPLE_ERROR.to_owned()), cx),
            "error-long" => state.report_error(StateError::Message(LONG_ERROR.to_owned()), cx),
            "remove" => {
                if let Some(repository) = state.repositories().first().cloned() {
                    let repository = Box::new(repository);
                    state.show_popup(Popup::RemoveRepository { repository }, cx);
                }
            }
            "changes-selection" => changes::preview_selection(state, cx),
            "changes-committing" => changes::slow_commits(state, cx),
            "changes-draft" => changes::restore_draft(state, cx),
            "history" => {
                if let Some(repository) = state.selected_repository().cloned() {
                    repository.update(cx, |repository, cx| {
                        repository.select_section(RepositorySection::History, cx);
                    });
                }
            }
            other => apply_feature_scene(other, state, cx),
        }
    });
}

fn modifiers_changed(modifiers: Modifiers) -> PlatformInput {
    PlatformInput::ModifiersChanged(ModifiersChangedEvent {
        modifiers,
        capslock: Capslock::default(),
    })
}

fn simulate_keystroke(token: &str, window: &mut Window, cx: &mut App) {
    if token == ALT_TAP {
        window.dispatch_event(modifiers_changed(Modifiers::alt()), cx);
        window.dispatch_event(modifiers_changed(Modifiers::none()), cx);
    } else if let Ok(keystroke) = Keystroke::parse_with_os(token, OperatingSystem::Windows) {
        window.dispatch_keystroke(keystroke, cx);
    }
}

fn simulate_keystrokes(cx: &App) {
    let Ok(keystrokes) = env::var(KEYSTROKES_VARIABLE) else {
        return;
    };
    cx.spawn(async move |cx| {
        cx.background_executor().timer(KEYSTROKES_DELAY).await;
        cx.update(|cx| {
            let Some(window) = cx.windows().first().copied() else {
                return;
            };
            let simulated = window.update(cx, |_, window, cx| {
                for token in keystrokes.split_whitespace() {
                    simulate_keystroke(token, window, cx);
                }
            });
            if let Err(error) = simulated {
                log::error!("cannot simulate the keystrokes: {error:#}");
            }
        });
    })
    .detach();
}

fn main() -> Result<()> {
    let scene = env::var(SCENE_VARIABLE).unwrap_or_default();
    let fixture = Fixture::create()?;
    let services = services(&fixture, &scene)?;
    let requests = Requests {
        clone: clone_request(&fixture, &scene)?,
        add: add_request(&fixture, &scene),
    };
    let _kept_paths: Vec<PathBuf> = fixture.repositories.clone();
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        desktop_kit::init(cx);
        Theme::install(appearance(), cx);
        services.install(cx);
        AppState::install(cx);
        accounts_scenes::install(&scene, cx);
        desktop_ui::init(cx);
        apply_scene(&scene, requests, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        accounts_scenes::open_window(&scene, cx);
        simulate_keystrokes(cx);
    });
    drop(fixture);
    Ok(())
}
