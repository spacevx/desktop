use std::path::{Path, PathBuf};

use super::{CommandLine, LaunchPlan, ProcessWindow, detached_plan, shell_plan};
use crate::integrations::{FoundShell, Shell};

const REPOSITORY: &str = r"C:\repositories\my project";

fn found(shell: Shell, path: &str) -> FoundShell {
    FoundShell {
        shell,
        path: PathBuf::from(path),
        extra_arguments: Vec::new(),
    }
}

fn verbatim(shell: &FoundShell) -> String {
    let plan = shell_plan(
        shell,
        Path::new(REPOSITORY),
        Some(r"C:\Windows\system32\cmd.exe"),
    );
    assert_eq!(plan.program, PathBuf::from(r"C:\Windows\system32\cmd.exe"));
    assert_eq!(plan.directory.as_deref(), Some(Path::new(REPOSITORY)));
    assert_eq!(plan.window, ProcessWindow::Hidden);
    match plan.command_line {
        CommandLine::Verbatim(line) => line,
        CommandLine::Arguments(arguments) => panic!("unexpected arguments {arguments:?}"),
    }
}

#[test]
fn starts_console_shells_in_their_own_window() {
    let mut cmd = found(Shell::Cmd, r"C:\Windows\system32\cmd.exe");
    cmd.extra_arguments = vec![
        "/K".to_owned(),
        r#""C:\Windows\system32\doskey.exe git=^"C:\Git\cmd\git.exe^" $*""#.to_owned(),
    ];
    assert_eq!(
        verbatim(&cmd),
        r#"/d /s /c "START "Command Prompt" "C:\Windows\system32\cmd.exe" /K "C:\Windows\system32\doskey.exe git=^"C:\Git\cmd\git.exe^" $*"""#
    );
    assert_eq!(
        verbatim(&found(Shell::PowerShell, r"C:\ps\powershell.exe")),
        r#"/d /s /c "START "PowerShell" "C:\ps\powershell.exe"""#
    );
    assert_eq!(
        verbatim(&found(Shell::PowerShellCore, r"C:\pwsh\pwsh.exe")),
        r#"/d /s /c "START "PowerShell Core" "C:\pwsh\pwsh.exe" -WorkingDirectory "C:\repositories\my project"""#
    );
    assert_eq!(
        verbatim(&found(Shell::Wsl, r"C:\Windows\System32\wsl.exe")),
        r#"/d /s /c "START "WSL" "C:\Windows\System32\wsl.exe"""#
    );
}

#[test]
fn passes_the_repository_to_terminal_applications() {
    assert_eq!(
        verbatim(&found(Shell::GitBash, r"C:\Git\git-bash.exe")),
        r#"/d /s /c ""C:\Git\git-bash.exe" --cd="C:\repositories\my project"""#
    );
    assert_eq!(
        verbatim(&found(Shell::Hyper, r"C:\hyper\Hyper.exe")),
        r#"/d /s /c ""C:\hyper\Hyper.exe" "C:\repositories\my project"""#
    );
    assert_eq!(
        verbatim(&found(Shell::Alacritty, r"C:\alacritty.exe")),
        r#"/d /s /c ""C:\alacritty.exe" --working-directory "C:\repositories\my project"""#
    );
    assert_eq!(
        verbatim(&found(Shell::Warp, r"C:\warp\warp.exe")),
        r#"/d /s /c ""C:\warp\warp.exe" warp://action/new_tab?path="C:\repositories\my project"""#
    );
    assert_eq!(
        verbatim(&found(Shell::WindowsTerminal, r"C:\apps\wt.exe")),
        r#"/d /s /c ""C:\apps\wt.exe" -d .""#
    );
    assert_eq!(
        verbatim(&found(Shell::FluentTerminal, r"C:\apps\flute.exe")),
        r#"/d /s /c ""C:\apps\flute.exe" new""#
    );
}

#[test]
fn passes_the_cygwin_path_through_the_environment() {
    for path in [
        r"C:\repositories\project$(name)",
        r"C:\repositories\project%name%",
        r"C:\repositories\project&notes",
        r"\\server\share\project",
    ] {
        let plan = shell_plan(
            &found(Shell::Cygwin, r"C:\cygwin\bin\mintty.exe"),
            Path::new(path),
            None,
        );
        assert_eq!(
            plan,
            LaunchPlan {
                program: PathBuf::from(r"C:\cygwin\bin\mintty.exe"),
                command_line: CommandLine::Arguments(vec![
                    "/bin/sh".to_owned(),
                    "-lc".to_owned(),
                    r#"cd -- "$(cygpath -- "$GITHUB_DESKTOP_CYGWIN_OPEN_PATH")" && exec bash"#
                        .to_owned(),
                ]),
                directory: Some(PathBuf::from(path)),
                environment: vec![(
                    "GITHUB_DESKTOP_CYGWIN_OPEN_PATH".to_owned(),
                    path.to_owned()
                )],
                window: ProcessWindow::Inherited,
            }
        );
    }
}

#[test]
fn falls_back_to_cmd_when_there_is_no_command_interpreter_variable() {
    let plan = shell_plan(
        &found(Shell::PowerShell, "ps.exe"),
        Path::new(REPOSITORY),
        None,
    );
    assert_eq!(plan.program, PathBuf::from("cmd.exe"));
}

#[test]
fn detaches_editors() {
    let plan = detached_plan(
        Path::new(r"C:\Code\code.exe"),
        vec![REPOSITORY.to_owned()],
        None,
    );
    assert_eq!(plan.window, ProcessWindow::Detached);
    assert_eq!(
        plan.command_line,
        CommandLine::Arguments(vec![REPOSITORY.to_owned()])
    );
    assert_eq!(plan.directory, None);
}
