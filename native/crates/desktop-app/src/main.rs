#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{process::ExitCode, sync::Arc};

use anyhow::{Context, Result};
use desktop_git::{Git, GitInstallation, HookInterception};
use desktop_kit::{Appearance, Assets, Theme};
use desktop_state::{AppState, Services, Storage};
use desktop_storage::{Database, default_database_path};

#[cfg(debug_assertions)]
fn development_installation() -> Option<GitInstallation> {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)?;
    GitInstallation::at(workspace.join("vendor").join("git")).ok()
}

#[cfg(not(debug_assertions))]
const fn development_installation() -> Option<GitInstallation> {
    None
}

fn git_installation() -> Result<GitInstallation> {
    GitInstallation::locate()
        .or_else(|error| development_installation().ok_or(error))
        .context("cannot find the bundled Git")
}

fn services() -> Result<Services> {
    let path = default_database_path().context("cannot locate the application data")?;
    let database = Database::open(&path)
        .with_context(|| format!("cannot open the database at {}", path.display()))?;
    let git = Git::new(git_installation()?);
    let git = if let Some(interception) = HookInterception::locate() {
        git.with_hook_interception(Arc::new(interception))
    } else {
        git
    };
    Ok(Services {
        git,
        storage: Storage::new(database),
    })
}

fn main() -> ExitCode {
    let services = match services() {
        Ok(services) => services,
        Err(error) => {
            log::error!("cannot start GitHub Desktop: {error:#}");
            return ExitCode::FAILURE;
        }
    };
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        desktop_kit::init(cx);
        Theme::install(Appearance::Light, cx);
        services.install(cx);
        AppState::install(cx);
        desktop_ui::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        desktop_ui::open_main_window(cx);
    });
    ExitCode::SUCCESS
}
