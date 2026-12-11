use std::{fs, path::Path, time::Duration};

use crate::{
    InstallError, Locations, Shell, ShortcutRequest, extract_payload,
    removal::{directory_size, remove_installation},
    uninstall_entry,
};

const PREVIOUS_INSTALLATION_PATIENCE: Duration = Duration::from_secs(5);
const BYTES_PER_KIB: u64 = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DesktopShortcut {
    #[default]
    Create,
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallOptions<'a> {
    pub version: &'a str,
    pub desktop_shortcut: DesktopShortcut,
}

fn shortcut_to(path: &Path, locations: &Locations) -> ShortcutRequest {
    ShortcutRequest {
        path: path.to_path_buf(),
        target: locations.executable(),
        working_directory: locations.install_root.clone(),
    }
}

fn create_shortcuts(
    locations: &Locations,
    shell: &dyn Shell,
    desktop_shortcut: DesktopShortcut,
) -> Result<(), InstallError> {
    let folder = locations.start_menu_folder();
    fs::create_dir_all(&folder).map_err(InstallError::io(format!(
        "cannot create {}",
        folder.display()
    )))?;
    shell.create_shortcut(&shortcut_to(&locations.start_menu_shortcut(), locations))?;
    match desktop_shortcut {
        DesktopShortcut::Create => {
            shell.create_shortcut(&shortcut_to(&locations.desktop_shortcut(), locations))
        }
        DesktopShortcut::Skip => Ok(()),
    }
}

pub fn install(
    payload: &[u8],
    locations: &Locations,
    shell: &dyn Shell,
    options: InstallOptions<'_>,
    on_progress: impl FnMut(f32),
) -> Result<(), InstallError> {
    if payload.is_empty() {
        return Err(InstallError::EmptyPayload);
    }
    remove_installation(&locations.install_root, PREVIOUS_INSTALLATION_PATIENCE)?;
    extract_payload(payload, &locations.install_root, on_progress)?;
    create_shortcuts(locations, shell, options.desktop_shortcut)?;
    let size = directory_size(&locations.install_root) / BYTES_PER_KIB;
    let size = u32::try_from(size).unwrap_or(u32::MAX);
    shell.register(&uninstall_entry(locations, options.version, size))
}

#[cfg(test)]
mod tests;
