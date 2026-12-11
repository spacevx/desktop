use std::path::{Path, PathBuf};

use super::{FoundShell, Shell};
use crate::integrations::{
    paths::join_normalized,
    probe::{Probe, RegistryData, RegistryRoot, plain_string_of},
};

const DEFAULT_WINDOWS: &str = r"C:\Windows";
const DEFAULT_COMMAND_PROMPT: &str = r"C:\Windows\System32\cmd.exe";
const DEFAULT_PATH_EXTENSIONS: &str = ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC";
const SYSTEM_ROOT_VARIABLE: &str = "%SystemRoot%";
const POWER_SHELL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\PowerShell.exe";
const POWER_SHELL_CORE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths\pwsh.exe";
const HYPER_KEY: &str = r"Software\Classes\Directory\Background\shell\Hyper\command";
const GIT_FOR_WINDOWS_KEY: &str = r"SOFTWARE\GitForWindows";
const CYGWIN_KEY: &str = r"SOFTWARE\Cygwin\setup";
const CYGWIN_WOW64_KEY: &str = r"SOFTWARE\WOW6432Node\Cygwin\setup";
const WARP_KEY: &str = r"Software\Warp.dev\Warp";
const ALACRITTY_KEY: &str = r"Directory\Background\shell\Open Alacritty here";
const WINDOWS_APPS: [&str; 2] = ["Microsoft", "WindowsApps"];

fn system_root(probe: &dyn Probe) -> String {
    probe
        .variable("SystemRoot")
        .unwrap_or_else(|| DEFAULT_WINDOWS.to_owned())
}

fn existing(probe: &dyn Probe, path: PathBuf, shell: Shell) -> Option<PathBuf> {
    if probe.exists(&path) {
        Some(path)
    } else {
        log::debug!(
            "[{}] registry entry found but does not exist at '{}'",
            shell.label(),
            path.display()
        );
        None
    }
}

pub(crate) fn find_git_on_path(probe: &dyn Probe) -> Option<PathBuf> {
    let extensions = probe
        .variable("PATHEXT")
        .unwrap_or_else(|| DEFAULT_PATH_EXTENSIONS.to_owned());
    let search_path = probe.variable("PATH").unwrap_or_default();
    let directories = std::iter::once(PathBuf::from(system_root(probe)))
        .chain(std::env::split_paths(&search_path))
        .filter(|directory| !directory.as_os_str().is_empty());
    for directory in directories {
        let found = extensions
            .split(';')
            .filter(|extension| !extension.is_empty())
            .map(|extension| directory.join(format!("git{}", extension.to_lowercase())))
            .find(|candidate| probe.exists(candidate));
        if found.is_some() {
            return found;
        }
    }
    None
}

pub(super) fn command_prompt(probe: &dyn Probe) -> FoundShell {
    let root = probe
        .variable("WINDIR")
        .unwrap_or_else(|| DEFAULT_WINDOWS.to_owned());
    let extra_arguments = find_git_on_path(probe).map_or_else(Vec::new, |git| {
        let doskey = format!(
            "\"{root}\\system32\\doskey.exe git=^\"{}^\" $*\"",
            git.display()
        );
        vec!["/K".to_owned(), doskey]
    });
    FoundShell {
        shell: Shell::Cmd,
        path: PathBuf::from(
            probe
                .variable("comspec")
                .unwrap_or_else(|| DEFAULT_COMMAND_PROMPT.to_owned()),
        ),
        extra_arguments,
    }
}

pub(super) fn expand_system_root(path: &str, root: &str) -> String {
    match (
        path.get(..SYSTEM_ROOT_VARIABLE.len()),
        path.get(SYSTEM_ROOT_VARIABLE.len()..),
    ) {
        (Some(prefix), Some(rest)) if prefix.eq_ignore_ascii_case(SYSTEM_ROOT_VARIABLE) => {
            format!("{root}{rest}")
        }
        _ => path.to_owned(),
    }
}

pub(super) fn power_shell(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::LocalMachine, POWER_SHELL_KEY);
    let path = match &values.first()?.data {
        RegistryData::String(path) | RegistryData::ExpandString(path) => path,
        RegistryData::Other => return None,
    };
    let expanded = expand_system_root(path, &system_root(probe));
    existing(probe, PathBuf::from(expanded), Shell::PowerShell)
}

pub(super) fn power_shell_core(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::LocalMachine, POWER_SHELL_CORE_KEY);
    let path = values.first()?.plain_string()?;
    existing(probe, PathBuf::from(path), Shell::PowerShellCore)
}

pub(super) fn first_quoted(text: &str) -> Option<&str> {
    text.char_indices()
        .filter(|(_, character)| matches!(character, '"' | '\''))
        .find_map(|(start, quote)| {
            let rest = text.get(start + 1..)?;
            rest.find(quote).and_then(|end| rest.get(..end))
        })
}

pub(super) fn hyper(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::CurrentUser, HYPER_KEY);
    let command = values.first()?.plain_string()?;
    let path = if let Some(path) = first_quoted(command) {
        PathBuf::from(path)
    } else {
        let Some(local) = probe.variable("LocalAppData") else {
            log::debug!(
                "[Hyper] LOCALAPPDATA environment variable is unset, aborting fallback behavior"
            );
            return None;
        };
        PathBuf::from(format!(r"{local}\hyper\Hyper.exe"))
    };
    existing(probe, path, Shell::Hyper)
}

pub(super) fn git_bash(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::LocalMachine, GIT_FOR_WINDOWS_KEY);
    let install = plain_string_of(&values, "InstallPath")?;
    existing(
        probe,
        join_normalized(install, &["git-bash.exe"]),
        Shell::GitBash,
    )
}

pub(super) fn cygwin(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::LocalMachine, CYGWIN_KEY);
    let wow64_values = probe.values(RegistryRoot::LocalMachine, CYGWIN_WOW64_KEY);
    let root = plain_string_of(&values, "rootdir")?;
    let path = join_normalized(root, &[r"bin\mintty.exe"]);
    if probe.exists(&path) {
        return Some(path);
    }
    let wow64_root = plain_string_of(&wow64_values, "rootdir")?;
    let wow64_path = join_normalized(wow64_root, &[r"bin\mintty.exe"]);
    probe.exists(&wow64_path).then_some(wow64_path)
}

fn old_warp(probe: &dyn Probe) -> Option<PathBuf> {
    let candidates = [
        ("LocalAppData", ["warp", "Warp", "warp.exe"].as_slice()),
        ("ProgramFiles", ["Warp", "warp.exe"].as_slice()),
        ("ProgramFiles(x86)", ["Warp", "warp.exe"].as_slice()),
    ];
    let found = candidates.iter().find_map(|(variable, parts)| {
        let path = join_normalized(&probe.variable(variable)?, parts);
        probe.exists(&path).then_some(path)
    });
    if found.is_none() {
        log::debug!("[Warp] no installation path found, aborting fallback behavior");
    }
    found
}

pub(super) fn warp(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::CurrentUser, WARP_KEY);
    if values.is_empty() {
        return None;
    }
    plain_string_of(&values, "InstallationPath")
        .map(PathBuf::from)
        .filter(|path| probe.exists(path))
        .or_else(|| old_warp(probe))
}

pub(super) fn wsl(probe: &dyn Probe) -> Option<PathBuf> {
    let system32 = Path::new(&system_root(probe)).join("System32");
    let wsl = system32.join("wsl.exe");
    let configuration = system32.join("wslconfig.exe");
    if !probe.exists(&wsl) || !probe.exists(&configuration) {
        log::debug!(
            "[WSL] wsl.exe or wslconfig.exe does not exist in '{}'",
            system32.display()
        );
        return None;
    }
    if probe.succeeds(&configuration, &["/list"]) {
        Some(wsl)
    } else {
        log::debug!("[WSL] found wsl.exe and wslconfig.exe, but no distros are installed");
        None
    }
}

pub(super) fn alacritty(probe: &dyn Probe) -> Option<PathBuf> {
    let values = probe.values(RegistryRoot::ClassesRoot, ALACRITTY_KEY);
    let icon = plain_string_of(&values, "Icon")?;
    existing(probe, PathBuf::from(icon), Shell::Alacritty)
}

fn windows_app(probe: &dyn Probe, executable: &str) -> Option<PathBuf> {
    let local = probe.variable("LocalAppData")?;
    let mut parts = WINDOWS_APPS.to_vec();
    parts.push(executable);
    let path = join_normalized(&local, &parts);
    probe.exists(&path).then_some(path)
}

pub(super) fn windows_terminal(probe: &dyn Probe) -> Option<PathBuf> {
    windows_app(probe, "wt.exe")
}

pub(super) fn fluent_terminal(probe: &dyn Probe) -> Option<PathBuf> {
    windows_app(probe, "flute.exe")
}
