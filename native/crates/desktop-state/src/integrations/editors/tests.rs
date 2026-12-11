use std::path::PathBuf;

use super::{
    UNINSTALL, WOW64_UNINSTALL, detect_editors, executable_from_display_icon, jetbrains_keys,
    toolbox_name, year_of_days,
};
use crate::integrations::probe::{RegistryRoot, fake::FakeProbe};

const VSCODE_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{771FD6B0-FA20-440A-A002-3B3BAC16DC50}_is1";

#[test]
fn computes_the_calendar_year() {
    assert_eq!(year_of_days(0), 1970);
    assert_eq!(year_of_days(20_454), 2026);
    assert_eq!(year_of_days(20_453), 2025);
    assert_eq!(year_of_days(20_818), 2026);
    assert_eq!(year_of_days(20_819), 2027);
}

#[test]
fn generates_jetbrains_keys_newest_first() {
    let keys = jetbrains_keys("GoLand", 2026);
    assert_eq!(keys.len(), 3 * 5 * 6 * 2);
    let first = keys.first().unwrap();
    assert_eq!(first.root, RegistryRoot::CurrentUser);
    assert_eq!(first.path, format!(r"{UNINSTALL}\GoLand 2026.5.5"));
    let second = keys.get(1).unwrap();
    assert_eq!(second.root, RegistryRoot::LocalMachine);
    assert_eq!(second.path, format!(r"{WOW64_UNINSTALL}\GoLand 2026.5.5"));
    let last = keys.last().unwrap();
    assert_eq!(last.path, format!(r"{WOW64_UNINSTALL}\GoLand 2024.1"));
}

#[test]
fn reads_toolbox_names_like_the_desktop_pattern() {
    assert_eq!(
        toolbox_name("JetBrains Toolbox (Rider)"),
        Some("JetBrains Toolbox (Rider)")
    );
    assert_eq!(
        toolbox_name("JetBrains Toolbox (IDEA (EAP)) extra"),
        Some("JetBrains Toolbox (IDEA (EAP))")
    );
    assert_eq!(toolbox_name("JetBrains Toolbox"), None);
    assert_eq!(toolbox_name("JetBrains Toolbox (open"), None);
}

#[test]
fn cleans_display_icon_values() {
    assert_eq!(
        executable_from_display_icon(r#""C:\Path\app.exe",0"#),
        PathBuf::from(r"C:\Path\app.exe")
    );
    assert_eq!(
        executable_from_display_icon(r"C:\Path\app.exe"),
        PathBuf::from(r"C:\Path\app.exe")
    );
}

#[test]
fn finds_editors_whose_registry_entries_match() {
    let mut probe = FakeProbe::default();
    probe.key(
        RegistryRoot::CurrentUser,
        VSCODE_KEY,
        &[
            ("DisplayName", "Microsoft Visual Studio Code (User)"),
            ("Publisher", "Microsoft Corporation"),
            ("InstallLocation", r"C:\Code\"),
        ],
    );
    probe.file(r"C:\Code\code.exe");
    probe.key(
        RegistryRoot::LocalMachine,
        &format!(r"{UNINSTALL}\Notepad++"),
        &[
            ("DisplayName", "Notepad++ (64-bit x64)"),
            ("Publisher", "Someone else"),
            ("DisplayIcon", r"C:\npp\notepad++.exe"),
        ],
    );
    probe.file(r"C:\npp\notepad++.exe");
    let editors = detect_editors(&probe);
    let names: Vec<&str> = editors.iter().map(|found| found.editor.as_str()).collect();
    assert_eq!(names, ["Visual Studio Code"]);
    assert_eq!(editors[0].path, PathBuf::from(r"C:\Code\code.exe"));
}

#[test]
fn skips_editors_whose_executable_is_missing() {
    let mut probe = FakeProbe::default();
    probe.key(
        RegistryRoot::CurrentUser,
        VSCODE_KEY,
        &[
            ("DisplayName", "Microsoft Visual Studio Code"),
            ("Publisher", "Microsoft Corporation"),
            ("InstallLocation", r"C:\Code"),
        ],
    );
    assert_eq!(detect_editors(&probe), Vec::new());
}

#[test]
fn adds_jetbrains_toolbox_products() {
    let mut probe = FakeProbe::default();
    probe.subkeys.insert(
        (RegistryRoot::CurrentUser, UNINSTALL.to_owned()),
        vec![
            "JetBrains Toolbox (Rider 2)".to_owned(),
            "JetBrains Toolbox (Nameless)".to_owned(),
        ],
    );
    probe.key(
        RegistryRoot::CurrentUser,
        &format!(r"{UNINSTALL}\JetBrains Toolbox (Rider 2)"),
        &[
            ("DisplayName", "Rider"),
            ("Publisher", "JetBrains s.r.o."),
            ("DisplayIcon", r#""C:\Rider\bin\rider64.exe",0"#),
        ],
    );
    probe.file(r"C:\Rider\bin\rider64.exe");
    let editors = detect_editors(&probe);
    assert_eq!(editors.len(), 1);
    assert_eq!(editors[0].editor, "JetBrains Toolbox (Rider 2)");
    assert_eq!(editors[0].path, PathBuf::from(r"C:\Rider\bin\rider64.exe"));
}
