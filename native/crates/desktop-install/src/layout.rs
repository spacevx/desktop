use std::path::{Path, PathBuf};

use desktop_win::known_folder::{KnownFolder, known_folder};

use crate::InstallError;

pub const PRODUCT_NAME: &str = "GitHub Desktop Native";
pub const PUBLISHER: &str = "GitHub, Inc.";
pub const INSTALL_DIRECTORY: &str = "GitHubDesktopNative";
pub const APP_EXECUTABLE: &str = "GitHub Desktop Native.exe";
pub const UNINSTALLER_EXECUTABLE: &str = "uninstall.exe";
pub const SHORTCUT_FOLDER: &str = "GitHub, Inc";
pub const SHORTCUT_FILE: &str = "GitHub Desktop Native.lnk";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locations {
    pub install_root: PathBuf,
    pub programs: PathBuf,
    pub desktop: PathBuf,
}

impl Locations {
    pub fn of_current_user() -> Result<Self, InstallError> {
        Ok(Self {
            install_root: known_folder(KnownFolder::LocalAppData)?.join(INSTALL_DIRECTORY),
            programs: known_folder(KnownFolder::Programs)?,
            desktop: known_folder(KnownFolder::Desktop)?,
        })
    }

    #[must_use]
    pub fn with_install_root(mut self, install_root: &Path) -> Self {
        install_root.clone_into(&mut self.install_root);
        self
    }

    pub fn executable(&self) -> PathBuf {
        self.install_root.join(APP_EXECUTABLE)
    }

    pub fn uninstaller(&self) -> PathBuf {
        self.install_root.join(UNINSTALLER_EXECUTABLE)
    }

    pub fn start_menu_folder(&self) -> PathBuf {
        self.programs.join(SHORTCUT_FOLDER)
    }

    pub fn start_menu_shortcut(&self) -> PathBuf {
        self.start_menu_folder().join(SHORTCUT_FILE)
    }

    pub fn desktop_shortcut(&self) -> PathBuf {
        self.desktop.join(SHORTCUT_FILE)
    }
}
