use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command as Process, Stdio},
};

use desktop_install::InstallError;

use crate::arguments::{Interaction, finish_flag};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

fn temporary_copy() -> PathBuf {
    env::temp_dir().join(format!(
        "GitHubDesktopNative-uninstall-{}.exe",
        std::process::id()
    ))
}

pub(crate) fn from_temporary_copy(interaction: Interaction) -> Result<(), InstallError> {
    let executable =
        env::current_exe().map_err(InstallError::io("cannot locate the uninstaller"))?;
    let root = executable
        .parent()
        .map(PathBuf::from)
        .ok_or_else(|| InstallError::InUse(executable.clone()))?;
    let copy = temporary_copy();
    fs::copy(&executable, &copy).map_err(InstallError::io(format!(
        "cannot copy the uninstaller to {}",
        copy.display()
    )))?;
    let mut process = Process::new(&copy);
    process.arg(finish_flag()).arg(&root);
    if let Some(flag) = interaction.flag() {
        process.arg(flag);
    }
    process
        .current_dir(env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS)
        .spawn()
        .map_err(InstallError::io("cannot start the uninstaller"))?;
    Ok(())
}

pub(crate) fn delete_temporary_copy() {
    let Ok(executable) = env::current_exe() else {
        return;
    };
    let command = format!(
        "ping -n 3 127.0.0.1 > nul & del /f /q \"{}\"",
        executable.display()
    );
    let spawned = Process::new("cmd.exe")
        .raw_arg("/d /c")
        .raw_arg(command)
        .current_dir(env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    drop(spawned);
}
