mod entry;
mod install;
mod layout;
mod payload;
mod removal;
mod shell;
mod uninstall;

use std::{io, path::PathBuf};

use thiserror::Error;

pub use entry::{RegistryValue, UNINSTALL_KEY, UninstallEntry, uninstall_entry};
pub use install::{DesktopShortcut, InstallOptions, install};
pub use layout::{
    APP_EXECUTABLE, INSTALL_DIRECTORY, Locations, PRODUCT_NAME, PUBLISHER, SHORTCUT_FILE,
    SHORTCUT_FOLDER, UNINSTALLER_EXECUTABLE,
};
pub use payload::{extract_payload, write_payload};
pub use shell::{Shell, ShortcutRequest, WindowsShell};
pub use uninstall::uninstall;

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("{context}: {source}")]
    Io { context: String, source: io::Error },
    #[error(
        "this installer does not contain GitHub Desktop Native. Build it with `cargo xtask package`."
    )]
    EmptyPayload,
    #[error("GitHub Desktop Native is running from {0}. Close it and try again.")]
    InUse(PathBuf),
    #[error("{0} is not an installation of GitHub Desktop Native.")]
    NotInstalled(PathBuf),
    #[error("cannot locate the folders of the current user: {0}")]
    KnownFolder(#[from] desktop_win::known_folder::KnownFolderError),
    #[error("{0}")]
    Shortcut(#[from] desktop_win::shortcut::ShortcutError),
    #[error("cannot update the list of installed apps: {0}")]
    Registry(#[from] windows_core::Error),
}

impl InstallError {
    pub fn io(context: impl Into<String>) -> impl FnOnce(io::Error) -> Self {
        let context = context.into();
        move |source| Self::Io { context, source }
    }
}
