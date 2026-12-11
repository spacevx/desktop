use std::{cell::RefCell, fs, os::windows::fs::OpenOptionsExt, path::Path, time::Duration};

use tempfile::TempDir;

use super::{DesktopShortcut, InstallOptions, install};
use crate::{
    InstallError, Locations, RegistryValue, Shell, ShortcutRequest, UninstallEntry, uninstall,
    write_payload,
};

#[derive(Default)]
struct RecordingShell {
    shortcuts: RefCell<Vec<ShortcutRequest>>,
    entries: RefCell<Vec<UninstallEntry>>,
    unregistered: RefCell<usize>,
}

impl Shell for RecordingShell {
    fn create_shortcut(&self, request: &ShortcutRequest) -> Result<(), InstallError> {
        fs::write(&request.path, b"shortcut").unwrap();
        self.shortcuts.borrow_mut().push(request.clone());
        Ok(())
    }

    fn register(&self, entry: &UninstallEntry) -> Result<(), InstallError> {
        self.entries.borrow_mut().push(entry.clone());
        Ok(())
    }

    fn unregister(&self) -> Result<(), InstallError> {
        *self.unregistered.borrow_mut() += 1;
        Ok(())
    }
}

struct Sandbox {
    directory: TempDir,
    locations: Locations,
}

impl Sandbox {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let locations = Locations {
            install_root: directory.path().join("Local").join("GitHubDesktopNative"),
            programs: directory.path().join("Programs"),
            desktop: directory.path().join("Desktop"),
        };
        fs::create_dir_all(&locations.programs).unwrap();
        fs::create_dir_all(&locations.desktop).unwrap();
        Self {
            directory,
            locations,
        }
    }

    fn user_data(&self) -> std::path::PathBuf {
        self.directory
            .path()
            .join("Roaming")
            .join("GitHub Desktop Native")
    }
}

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn payload(files: &[(&str, &str)]) -> Vec<u8> {
    let source = tempfile::tempdir().unwrap();
    for (relative, contents) in files {
        write(source.path(), relative, contents);
    }
    let mut bytes = Vec::new();
    write_payload(source.path(), &mut bytes).unwrap();
    bytes
}

fn app_payload() -> Vec<u8> {
    payload(&[
        ("GitHub Desktop Native.exe", "app"),
        ("desktop-trampoline.exe", "trampoline"),
        ("uninstall.exe", "uninstaller"),
        ("git/cmd/git.exe", "git"),
        ("LICENSE.txt", "MIT"),
    ])
}

const FILE_SHARE_READ: u32 = 1;

const OPTIONS: InstallOptions<'static> = InstallOptions {
    version: "0.1.0",
    desktop_shortcut: DesktopShortcut::Create,
};

#[test]
fn extracts_the_app_and_reports_progress() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    let mut progress = Vec::new();
    install(
        &app_payload(),
        &sandbox.locations,
        &shell,
        OPTIONS,
        |step| {
            progress.push(step);
        },
    )
    .unwrap();
    let root = &sandbox.locations.install_root;
    assert_eq!(
        fs::read_to_string(root.join("GitHub Desktop Native.exe")).unwrap(),
        "app"
    );
    assert_eq!(
        fs::read_to_string(root.join("git/cmd/git.exe")).unwrap(),
        "git"
    );
    assert_eq!(fs::read_to_string(root.join("LICENSE.txt")).unwrap(), "MIT");
    assert!(root.join("uninstall.exe").is_file());
    assert_ne!(progress.len(), 0);
    assert!(progress.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!((progress.last().copied().unwrap() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn creates_the_start_menu_and_desktop_shortcuts() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    let shortcuts = shell.shortcuts.borrow();
    let paths: Vec<_> = shortcuts
        .iter()
        .map(|shortcut| shortcut.path.clone())
        .collect();
    assert_eq!(
        paths,
        [
            sandbox
                .locations
                .programs
                .join("GitHub, Inc")
                .join("GitHub Desktop Native.lnk"),
            sandbox.locations.desktop.join("GitHub Desktop Native.lnk"),
        ]
    );
    for shortcut in shortcuts.iter() {
        assert_eq!(
            shortcut.target,
            sandbox
                .locations
                .install_root
                .join("GitHub Desktop Native.exe")
        );
        assert_eq!(shortcut.working_directory, sandbox.locations.install_root);
    }
}

#[test]
fn skips_the_desktop_shortcut_on_request() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    let options = InstallOptions {
        desktop_shortcut: DesktopShortcut::Skip,
        ..OPTIONS
    };
    install(&app_payload(), &sandbox.locations, &shell, options, |_| {}).unwrap();
    assert_eq!(shell.shortcuts.borrow().len(), 1);
    assert!(!sandbox.locations.desktop_shortcut().exists());
}

#[test]
fn registers_the_uninstall_entry() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    let entries = shell.entries.borrow();
    let [entry] = entries.as_slice() else {
        panic!("expected one entry, got {entries:?}");
    };
    assert_eq!(
        entry.value("DisplayVersion"),
        Some(&RegistryValue::Text("0.1.0".to_owned()))
    );
    let uninstaller = sandbox.locations.install_root.join("uninstall.exe");
    assert_eq!(
        entry.value("UninstallString"),
        Some(&RegistryValue::Text(format!(
            "\"{}\" --uninstall",
            uninstaller.display()
        )))
    );
}

#[test]
fn replaces_a_previous_installation() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    let old = payload(&[
        ("GitHub Desktop Native.exe", "old"),
        ("obsolete.dll", "gone"),
    ]);
    install(&old, &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    let root = &sandbox.locations.install_root;
    assert_eq!(
        fs::read_to_string(root.join("GitHub Desktop Native.exe")).unwrap(),
        "app"
    );
    assert!(!root.join("obsolete.dll").exists());
    let leftovers: Vec<_> = fs::read_dir(root.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, ["GitHubDesktopNative"]);
}

#[test]
fn refuses_an_empty_payload_without_touching_the_installation() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    let result = install(&[], &sandbox.locations, &shell, OPTIONS, |_| {});
    assert!(matches!(result, Err(InstallError::EmptyPayload)));
    assert!(sandbox.locations.executable().is_file());
}

#[test]
fn reports_an_installation_in_use() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    let running = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(sandbox.locations.executable())
        .unwrap();
    let result = uninstall(&sandbox.locations, &shell, Duration::ZERO);
    assert!(matches!(result, Err(InstallError::InUse(_))));
    drop(running);
    assert!(sandbox.locations.executable().is_file());
}

#[test]
fn uninstalls_everything_but_the_user_data() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    write(&sandbox.user_data(), "desktop.sqlite3", "data");
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    uninstall(&sandbox.locations, &shell, Duration::ZERO).unwrap();
    assert!(!sandbox.locations.install_root.exists());
    assert!(!sandbox.locations.start_menu_shortcut().exists());
    assert!(!sandbox.locations.start_menu_folder().exists());
    assert!(!sandbox.locations.desktop_shortcut().exists());
    assert_eq!(*shell.unregistered.borrow(), 1);
    assert_eq!(
        fs::read_to_string(sandbox.user_data().join("desktop.sqlite3")).unwrap(),
        "data"
    );
}

#[test]
fn keeps_other_start_menu_entries_of_the_publisher() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    install(&app_payload(), &sandbox.locations, &shell, OPTIONS, |_| {}).unwrap();
    let other = sandbox
        .locations
        .start_menu_folder()
        .join("GitHub Desktop.lnk");
    fs::write(&other, b"other").unwrap();
    uninstall(&sandbox.locations, &shell, Duration::ZERO).unwrap();
    assert!(other.is_file());
}

#[test]
fn refuses_to_uninstall_a_folder_that_is_not_an_installation() {
    let sandbox = Sandbox::new();
    let shell = RecordingShell::default();
    write(&sandbox.locations.install_root, "notes.txt", "mine");
    let result = uninstall(&sandbox.locations, &shell, Duration::ZERO);
    assert!(matches!(result, Err(InstallError::NotInstalled(_))));
    assert!(sandbox.locations.install_root.join("notes.txt").is_file());
    assert_eq!(*shell.unregistered.borrow(), 0);
}
