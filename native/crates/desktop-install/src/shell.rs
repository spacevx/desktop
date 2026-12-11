use std::path::{Path, PathBuf};

use desktop_win::shortcut::{Shortcut, create_shortcut};
use windows_registry::CURRENT_USER;

use crate::{InstallError, RegistryValue, UNINSTALL_KEY, UninstallEntry};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutRequest {
    pub path: PathBuf,
    pub target: PathBuf,
    pub working_directory: PathBuf,
}

pub trait Shell {
    fn create_shortcut(&self, request: &ShortcutRequest) -> Result<(), InstallError>;
    fn register(&self, entry: &UninstallEntry) -> Result<(), InstallError>;
    fn unregister(&self) -> Result<(), InstallError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsShell;

fn description() -> &'static str {
    crate::PRODUCT_NAME
}

impl Shell for WindowsShell {
    fn create_shortcut(&self, request: &ShortcutRequest) -> Result<(), InstallError> {
        let target: &Path = &request.target;
        create_shortcut(&Shortcut {
            path: &request.path,
            target,
            working_directory: &request.working_directory,
            description: description(),
            icon: target,
        })?;
        Ok(())
    }

    fn register(&self, entry: &UninstallEntry) -> Result<(), InstallError> {
        let key = CURRENT_USER.create(entry.key)?;
        for (name, value) in &entry.values {
            match value {
                RegistryValue::Text(text) => key.set_string(name, text)?,
                RegistryValue::Number(number) => key.set_u32(name, *number)?,
            }
        }
        Ok(())
    }

    fn unregister(&self) -> Result<(), InstallError> {
        match CURRENT_USER.remove_tree(UNINSTALL_KEY) {
            Ok(()) => Ok(()),
            Err(error) if CURRENT_USER.open(UNINSTALL_KEY).is_err() => {
                drop(error);
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}
