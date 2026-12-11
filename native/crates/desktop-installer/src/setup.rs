use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

use desktop_install::{InstallError, InstallOptions, Locations, WindowsShell, install};

use crate::arguments::{Launch, SetupOptions};

const PAYLOAD: &[u8] = include_bytes!(env!("DESKTOP_INSTALLER_PAYLOAD_PATH"));
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) fn perform(options: SetupOptions) -> Result<PathBuf, InstallError> {
    let locations = Locations::of_current_user()?;
    let install_options = InstallOptions {
        version: VERSION,
        desktop_shortcut: options.desktop_shortcut,
    };
    install(PAYLOAD, &locations, &WindowsShell, install_options, |_| {})?;
    Ok(locations.executable())
}

pub(crate) fn launch(executable: &PathBuf, launch: Launch) -> Result<(), InstallError> {
    match launch {
        Launch::Never => Ok(()),
        Launch::AfterInstall => {
            let mut command = Command::new(executable);
            if let Some(directory) = executable.parent() {
                command.current_dir(directory);
            }
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(InstallError::io("cannot start GitHub Desktop Native"))?;
            Ok(())
        }
    }
}
