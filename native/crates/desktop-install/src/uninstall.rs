use std::{fs, time::Duration};

use crate::{
    InstallError, Locations, Shell,
    removal::{remove_file_if_present, remove_installation},
};

pub fn uninstall(
    locations: &Locations,
    shell: &dyn Shell,
    patience: Duration,
) -> Result<(), InstallError> {
    let root = &locations.install_root;
    if root.exists() && !locations.uninstaller().is_file() {
        return Err(InstallError::NotInstalled(root.clone()));
    }
    remove_installation(root, patience)?;
    remove_file_if_present(&locations.start_menu_shortcut())?;
    remove_file_if_present(&locations.desktop_shortcut())?;
    let _kept_when_not_empty = fs::remove_dir(locations.start_menu_folder());
    shell.unregister()
}
