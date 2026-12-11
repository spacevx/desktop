mod changes;
mod diff_scenes;
mod fixture;

use std::{env, path::PathBuf, time::Duration};

use anyhow::Result;
use desktop_kit::{Appearance, Assets, Theme};
use desktop_state::{
    AppState, Foldout, Popup, RepositorySection, Services, StateError, Storage, add_repositories,
};
use desktop_storage::Database;
use fixture::Fixture;
use futures_lite::future::block_on;
use gpui_kit::{
    App, Capslock, Keystroke, Modifiers, ModifiersChangedEvent, OperatingSystem, PlatformInput,
    Window,
};

const SCENE_VARIABLE: &str = "DESKTOP_SCENE";
const THEME_VARIABLE: &str = "DESKTOP_THEME";
const KEYSTROKES_VARIABLE: &str = "DESKTOP_KEYSTROKES";
const KEYSTROKES_DELAY: Duration = Duration::from_millis(1500);
const ALT_TAP: &str = "alt";
const BLANK_SCENE: &str = "blank";
const CLEAN_REPOSITORY: &str = "clean-notes";
const DIVERGED_REPOSITORY: &str = "sync-notes";
const SAMPLE_ERROR: &str = "fatal: unable to access 'https://example.com/desktop.git/': Could not resolve host: example.com";

fn appearance() -> Appearance {
    match env::var(THEME_VARIABLE).as_deref() {
        Ok("dark") => Appearance::Dark,
        _ => Appearance::Light,
    }
}

fn services(fixture: &Fixture, scene: &str) -> Result<Services> {
    let storage = Storage::new(Database::open_in_memory()?);
    if scene != BLANK_SCENE {
        block_on(add_repositories(
            &fixture.git,
            &storage,
            &fixture.repositories,
        ))?;
    }
    Ok(Services {
        git: fixture.git.clone(),
        storage,
    })
}

fn select_repository_named(
    state: &mut AppState,
    name: &str,
    cx: &mut gpui_kit::Context<'_, AppState>,
) {
    let found = state
        .repositories()
        .iter()
        .find(|repository| repository.name() == name);
    if let Some(id) = found.map(|repository| repository.id) {
        state.select_repository(id, cx);
    }
}

fn apply_scene(scene: &str, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        select_repository_named(state, "desktop-fixture", cx);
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
            other => diff_scenes::apply(other, state, cx),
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
    let _kept_paths: Vec<PathBuf> = fixture.repositories.clone();
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        desktop_kit::init(cx);
        Theme::install(appearance(), cx);
        services.install(cx);
        AppState::install(cx);
        desktop_ui::init(cx);
        apply_scene(&scene, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        desktop_ui::open_main_window(cx);
        simulate_keystrokes(cx);
    });
    drop(fixture);
    Ok(())
}
