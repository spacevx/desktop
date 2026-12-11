#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod instance;

use std::{process::ExitCode, sync::Arc};

use anyhow::{Context, Result};
use desktop_git::{Git, GitInstallation, HookInterception};
use desktop_kit::{Appearance, Assets, Theme};
use desktop_state::{
    AccountsEnvironment, AccountsStore, AppState, CredentialServices, CredentialSetup, Credentials,
    Services, Storage, TRAMPOLINE_EXECUTABLE, WindowsCredentialVault, locate_trampoline,
    share_accounts_with_git,
};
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

fn with_credentials(git: Git, storage: &Storage) -> (Git, Option<CredentialServices>) {
    let Some(trampoline_executable) = locate_trampoline() else {
        log::warn!("cannot find {TRAMPOLINE_EXECUTABLE}, Git cannot ask for credentials");
        return (git, None);
    };
    let setup = CredentialSetup {
        git: git.clone(),
        storage: storage.clone(),
        vault: Arc::new(WindowsCredentialVault),
        trampoline_executable,
        application_version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    match futures_lite::future::block_on(CredentialServices::start(setup)) {
        Ok((git, credentials)) => (git, Some(credentials)),
        Err(error) => {
            log::error!("cannot start the credential trampoline: {error}");
            (git, None)
        }
    }
}

fn services() -> Result<(Services, Option<CredentialServices>)> {
    let path = default_database_path().context("cannot locate the application data")?;
    let database = Database::open(&path)
        .with_context(|| format!("cannot open the database at {}", path.display()))?;
    let storage = Storage::new(database);
    let git = Git::new(git_installation()?);
    let git = if let Some(interception) = HookInterception::locate() {
        git.with_hook_interception(Arc::new(interception))
    } else {
        git
    };
    let (git, credentials) = with_credentials(git, &storage);
    Ok((Services { git, storage }, credentials))
}

fn main() -> ExitCode {
    let listener = match instance::start() {
        instance::Startup::Primary(listener) => listener,
        instance::Startup::Forwarded => return ExitCode::SUCCESS,
    };
    instance::register_protocol();
    let (services, credentials) = match services() {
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
        if let Some(credentials) = credentials {
            Credentials::install(credentials, cx);
        }
        let accounts = AccountsStore::install(AccountsEnvironment::system(), cx);
        share_accounts_with_git(&accounts, cx);
        desktop_ui::init(cx);
        desktop_ui::apply_theme(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        desktop_ui::open_main_window(cx);
        if let Some(listener) = listener {
            instance::listen(listener, cx);
        }
        instance::handle_launch_arguments(cx);
    });
    ExitCode::SUCCESS
}
