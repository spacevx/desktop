mod finders;

use std::path::PathBuf;

use super::probe::Probe;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shell {
    #[default]
    Cmd,
    PowerShell,
    PowerShellCore,
    Hyper,
    GitBash,
    Cygwin,
    Wsl,
    WindowsTerminal,
    FluentTerminal,
    Alacritty,
    Warp,
}

impl Shell {
    pub const ALL: [Self; 11] = [
        Self::Cmd,
        Self::PowerShell,
        Self::PowerShellCore,
        Self::Hyper,
        Self::GitBash,
        Self::Cygwin,
        Self::Wsl,
        Self::WindowsTerminal,
        Self::FluentTerminal,
        Self::Alacritty,
        Self::Warp,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Cmd => "Command Prompt",
            Self::PowerShell => "PowerShell",
            Self::PowerShellCore => "PowerShell Core",
            Self::Hyper => "Hyper",
            Self::GitBash => "Git Bash",
            Self::Cygwin => "Cygwin",
            Self::Wsl => "WSL",
            Self::WindowsTerminal => "Windows Terminal",
            Self::FluentTerminal => "Fluent Terminal",
            Self::Alacritty => "Alacritty",
            Self::Warp => "Warp",
        }
    }

    pub fn parse(label: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|shell| shell.label() == label)
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundShell {
    pub shell: Shell,
    pub path: PathBuf,
    pub extra_arguments: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WslDetection {
    Enabled,
    Disabled,
}

impl WslDetection {
    pub(crate) fn of_environment() -> Self {
        let is_preview = std::env::var("GITHUB_DESKTOP_PREVIEW_FEATURES").as_deref() == Ok("1");
        if cfg!(debug_assertions) || is_preview {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

fn found(shell: Shell, path: Option<PathBuf>) -> Option<FoundShell> {
    path.map(|path| FoundShell {
        shell,
        path,
        extra_arguments: Vec::new(),
    })
}

pub(crate) fn detect_shells(probe: &dyn Probe, wsl: WslDetection) -> Vec<FoundShell> {
    let mut shells = vec![finders::command_prompt(probe)];
    shells.extend(found(Shell::PowerShell, finders::power_shell(probe)));
    shells.extend(found(
        Shell::PowerShellCore,
        finders::power_shell_core(probe),
    ));
    shells.extend(found(Shell::Hyper, finders::hyper(probe)));
    shells.extend(found(Shell::GitBash, finders::git_bash(probe)));
    shells.extend(found(Shell::Cygwin, finders::cygwin(probe)));
    shells.extend(found(Shell::Warp, finders::warp(probe)));
    if wsl == WslDetection::Enabled {
        shells.extend(found(Shell::Wsl, finders::wsl(probe)));
    }
    shells.extend(found(Shell::Alacritty, finders::alacritty(probe)));
    shells.extend(found(
        Shell::WindowsTerminal,
        finders::windows_terminal(probe),
    ));
    shells.extend(found(
        Shell::FluentTerminal,
        finders::fluent_terminal(probe),
    ));
    shells
}

pub fn find_shell_or_default(shells: &[FoundShell], shell: Shell) -> Option<&FoundShell> {
    shells
        .iter()
        .find(|found| found.shell == shell)
        .or_else(|| shells.iter().find(|found| found.shell == Shell::default()))
}

pub(crate) use self::finders::find_git_on_path;

#[cfg(test)]
mod tests;
