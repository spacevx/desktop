use std::{
    io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::{FoundShell, Shell};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const DEFAULT_COMMAND_INTERPRETER: &str = "cmd.exe";
const CYGWIN_PATH_VARIABLE: &str = "GITHUB_DESKTOP_CYGWIN_OPEN_PATH";
const CYGWIN_SCRIPT: &str =
    r#"cd -- "$(cygpath -- "$GITHUB_DESKTOP_CYGWIN_OPEN_PATH")" && exec bash"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CommandLine {
    Arguments(Vec<String>),
    Verbatim(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProcessWindow {
    Inherited,
    Hidden,
    Detached,
}

impl ProcessWindow {
    const fn creation_flags(self) -> u32 {
        match self {
            Self::Inherited => 0,
            Self::Hidden => CREATE_NO_WINDOW,
            Self::Detached => DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LaunchPlan {
    pub(crate) program: PathBuf,
    pub(crate) command_line: CommandLine,
    pub(crate) directory: Option<PathBuf>,
    pub(crate) environment: Vec<(String, String)>,
    pub(crate) window: ProcessWindow,
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn through_command_interpreter(
    interpreter: &str,
    words: &[String],
    directory: &Path,
) -> LaunchPlan {
    LaunchPlan {
        program: PathBuf::from(interpreter),
        command_line: CommandLine::Verbatim(format!("/d /s /c \"{}\"", words.join(" "))),
        directory: Some(directory.to_path_buf()),
        environment: Vec::new(),
        window: ProcessWindow::Hidden,
    }
}

fn start_words(title: &str, found: &FoundShell) -> Vec<String> {
    vec![
        "START".to_owned(),
        format!("\"{title}\""),
        quoted(&found.path),
    ]
}

fn shell_words(found: &FoundShell, path: &Path) -> Vec<String> {
    let target = quoted(path);
    match found.shell {
        Shell::Cmd => {
            let mut words = start_words("Command Prompt", found);
            words.extend(found.extra_arguments.iter().cloned());
            words
        }
        Shell::PowerShell => start_words("PowerShell", found),
        Shell::PowerShellCore => {
            let mut words = start_words("PowerShell Core", found);
            words.extend(["-WorkingDirectory".to_owned(), target]);
            words
        }
        Shell::Wsl => start_words("WSL", found),
        Shell::Hyper => vec![quoted(&found.path), target],
        Shell::Alacritty => vec![quoted(&found.path), format!("--working-directory {target}")],
        Shell::GitBash => vec![quoted(&found.path), format!("--cd={target}")],
        Shell::Warp => vec![
            quoted(&found.path),
            format!("warp://action/new_tab?path={target}"),
        ],
        Shell::WindowsTerminal => vec![quoted(&found.path), "-d .".to_owned()],
        Shell::FluentTerminal => vec![quoted(&found.path), "new".to_owned()],
        Shell::Cygwin => Vec::new(),
    }
}

pub(crate) fn shell_plan(found: &FoundShell, path: &Path, interpreter: Option<&str>) -> LaunchPlan {
    if found.shell == Shell::Cygwin {
        return LaunchPlan {
            program: found.path.clone(),
            command_line: CommandLine::Arguments(vec![
                "/bin/sh".to_owned(),
                "-lc".to_owned(),
                CYGWIN_SCRIPT.to_owned(),
            ]),
            directory: Some(path.to_path_buf()),
            environment: vec![(
                CYGWIN_PATH_VARIABLE.to_owned(),
                path.to_string_lossy().into_owned(),
            )],
            window: ProcessWindow::Inherited,
        };
    }
    through_command_interpreter(
        interpreter.unwrap_or(DEFAULT_COMMAND_INTERPRETER),
        &shell_words(found, path),
        path,
    )
}

pub(crate) fn detached_plan(
    program: &Path,
    arguments: Vec<String>,
    directory: Option<&Path>,
) -> LaunchPlan {
    LaunchPlan {
        program: program.to_path_buf(),
        command_line: CommandLine::Arguments(arguments),
        directory: directory.map(Path::to_path_buf),
        environment: Vec::new(),
        window: ProcessWindow::Detached,
    }
}

pub(crate) fn spawn(plan: &LaunchPlan) -> io::Result<()> {
    let mut command = Command::new(&plan.program);
    match &plan.command_line {
        CommandLine::Arguments(arguments) => command.args(arguments),
        CommandLine::Verbatim(line) => command.raw_arg(line),
    };
    if let Some(directory) = &plan.directory {
        command.current_dir(directory);
    }
    command
        .envs(plan.environment.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(plan.window.creation_flags())
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests;
