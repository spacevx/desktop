use std::path::PathBuf;

use super::{
    FoundShell, Shell, WslDetection, detect_shells, find_shell_or_default,
    finders::{expand_system_root, find_git_on_path, first_quoted},
};
use crate::integrations::probe::{RegistryData, RegistryRoot, RegistryValue, fake::FakeProbe};

fn base_probe() -> FakeProbe {
    let mut probe = FakeProbe::default();
    probe.set_variable("SystemRoot", r"C:\Windows");
    probe.set_variable("WINDIR", r"C:\Windows");
    probe.set_variable("comspec", r"C:\Windows\system32\cmd.exe");
    probe.set_variable("PATHEXT", ".COM;.EXE");
    probe
}

fn shells_of(probe: &FakeProbe) -> Vec<Shell> {
    detect_shells(probe, WslDetection::Enabled)
        .into_iter()
        .map(|found| found.shell)
        .collect()
}

#[test]
fn parses_labels_and_falls_back_to_the_command_prompt() {
    for shell in Shell::ALL {
        assert_eq!(Shell::parse(shell.label()), shell);
    }
    assert_eq!(Shell::parse("Bash"), Shell::Cmd);
    assert_eq!(Shell::default().label(), "Command Prompt");
}

#[test]
fn always_offers_the_command_prompt_with_a_git_alias_when_git_is_on_the_path() {
    let mut probe = base_probe();
    assert_eq!(
        detect_shells(&probe, WslDetection::Disabled),
        [FoundShell {
            shell: Shell::Cmd,
            path: PathBuf::from(r"C:\Windows\system32\cmd.exe"),
            extra_arguments: Vec::new(),
        }]
    );
    probe.set_variable("PATH", r"C:\tools;C:\Program Files\Git\cmd");
    probe.file(r"C:\Program Files\Git\cmd\git.exe");
    let shells = detect_shells(&probe, WslDetection::Disabled);
    assert_eq!(
        shells[0].extra_arguments,
        [
            "/K",
            r#""C:\Windows\system32\doskey.exe git=^"C:\Program Files\Git\cmd\git.exe^" $*""#
        ]
    );
}

#[test]
fn looks_for_git_in_the_system_root_first() {
    let mut probe = base_probe();
    probe.set_variable("PATH", r"C:\bin");
    probe.file(r"C:\bin\git.exe");
    assert_eq!(
        find_git_on_path(&probe),
        Some(PathBuf::from(r"C:\bin\git.exe"))
    );
    probe.file(r"C:\Windows\git.com");
    assert_eq!(
        find_git_on_path(&probe),
        Some(PathBuf::from(r"C:\Windows\git.com"))
    );
}

#[test]
fn expands_the_system_root_of_power_shell() {
    assert_eq!(
        expand_system_root(r"%SYSTEMROOT%\system32\powershell.exe", r"D:\Win"),
        r"D:\Win\system32\powershell.exe"
    );
    assert_eq!(expand_system_root(r"C:\ps.exe", r"D:\Win"), r"C:\ps.exe");
    let mut probe = base_probe();
    probe.values.insert(
        (
            RegistryRoot::LocalMachine,
            r"Software\Microsoft\Windows\CurrentVersion\App Paths\PowerShell.exe".to_owned(),
        ),
        vec![RegistryValue {
            name: String::new(),
            data: RegistryData::ExpandString(
                r"%SystemRoot%\system32\WindowsPowerShell\v1.0\powershell.exe".to_owned(),
            ),
        }],
    );
    probe.file(r"C:\Windows\system32\WindowsPowerShell\v1.0\powershell.exe");
    assert_eq!(shells_of(&probe), [Shell::Cmd, Shell::PowerShell]);
}

#[test]
fn reads_the_first_quoted_hyper_path() {
    assert_eq!(
        first_quoted(r#""C:\hyper\app-3.0.2\Hyper.exe" "%V""#),
        Some(r"C:\hyper\app-3.0.2\Hyper.exe")
    );
    assert_eq!(first_quoted(r#"x 'a" b' c"#), Some(r#"a" b"#));
    assert_eq!(first_quoted("plain"), None);
}

#[test]
fn finds_registry_and_app_data_shells_in_desktop_order() {
    let mut probe = base_probe();
    probe.key(
        RegistryRoot::LocalMachine,
        r"SOFTWARE\GitForWindows",
        &[("InstallPath", r"C:\Program Files\Git")],
    );
    probe.file(r"C:\Program Files\Git\git-bash.exe");
    probe.key(
        RegistryRoot::ClassesRoot,
        r"Directory\Background\shell\Open Alacritty here",
        &[("Icon", r"C:\alacritty.exe")],
    );
    probe.file(r"C:\alacritty.exe");
    probe.set_variable("LocalAppData", r"C:\Users\me\AppData\Local");
    probe.file(r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\wt.exe");
    probe.key(
        RegistryRoot::CurrentUser,
        r"Software\Warp.dev\Warp",
        &[("Other", "x")],
    );
    probe.file(r"C:\Users\me\AppData\Local\warp\Warp\warp.exe");
    assert_eq!(
        shells_of(&probe),
        [
            Shell::Cmd,
            Shell::GitBash,
            Shell::Warp,
            Shell::Alacritty,
            Shell::WindowsTerminal
        ]
    );
}

#[test]
fn checks_the_32_bit_cygwin_only_after_the_64_bit_one() {
    let mut probe = base_probe();
    probe.key(
        RegistryRoot::LocalMachine,
        r"SOFTWARE\WOW6432Node\Cygwin\setup",
        &[("rootdir", r"C:\cygwin")],
    );
    probe.file(r"C:\cygwin\bin\mintty.exe");
    assert_eq!(shells_of(&probe), [Shell::Cmd]);
    probe.key(
        RegistryRoot::LocalMachine,
        r"SOFTWARE\Cygwin\setup",
        &[("rootdir", r"C:\cygwin64")],
    );
    assert_eq!(shells_of(&probe), [Shell::Cmd, Shell::Cygwin]);
}

#[test]
fn detects_wsl_only_when_enabled_and_a_distribution_exists() {
    let mut probe = base_probe();
    probe.file(r"C:\Windows\System32\wsl.exe");
    probe.file(r"C:\Windows\System32\wslconfig.exe");
    assert_eq!(shells_of(&probe), [Shell::Cmd]);
    probe
        .successful
        .insert(PathBuf::from(r"C:\Windows\System32\wslconfig.exe"));
    assert_eq!(shells_of(&probe), [Shell::Cmd, Shell::Wsl]);
    assert_eq!(detect_shells(&probe, WslDetection::Disabled).len(), 1);
}

#[test]
fn falls_back_to_the_default_shell() {
    let shells = [
        FoundShell {
            shell: Shell::Cmd,
            path: PathBuf::from("cmd.exe"),
            extra_arguments: Vec::new(),
        },
        FoundShell {
            shell: Shell::GitBash,
            path: PathBuf::from("git-bash.exe"),
            extra_arguments: Vec::new(),
        },
    ];
    assert_eq!(
        find_shell_or_default(&shells, Shell::GitBash).map(|found| found.shell),
        Some(Shell::GitBash)
    );
    assert_eq!(
        find_shell_or_default(&shells, Shell::Warp).map(|found| found.shell),
        Some(Shell::Cmd)
    );
}
