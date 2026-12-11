use std::path::Path;

use desktop_models::CommittedFileChange;
use desktop_state::{RepositoryState, commit_url, normalize_path, view_on_github_label};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, AppContext, ClipboardItem, Entity, Window};

use crate::{
    diff::panels::absolute_path,
    integrations::{editor_label, open_in_external_editor},
};

const MISSING_LABEL: &str = "File does not exist on disk";
const REVEAL_LABEL: &str = "Show in Explorer";
const DEFAULT_PROGRAM_LABEL: &str = "Open with default program";
const COPY_PATH_LABEL: &str = "Copy file path";
const COPY_RELATIVE_PATH_LABEL: &str = "Copy relative file path";
const RESTRICTED_EXTENSIONS: [&str; 5] = [".cmd", ".exe", ".bat", ".sh", ".lnk"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FileAction {
    Reveal,
    OpenInExternalEditor,
    OpenWithDefaultProgram,
    Copy(String),
    Open(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuEntry {
    Separator,
    Item {
        label: String,
        action: Option<FileAction>,
    },
}

impl MenuEntry {
    fn item(label: &str, action: Option<FileAction>) -> Self {
        Self::Item {
            label: label.to_owned(),
            action,
        }
    }

    fn native(&self) -> Entry {
        match self {
            Self::Separator => Entry::Separator,
            Self::Item { label, action } => Entry::Item {
                label: label.clone(),
                availability: match action {
                    Some(_) => Availability::Enabled,
                    None => Availability::Disabled,
                },
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MenuFile {
    pub(super) relative: String,
    pub(super) full: String,
    pub(super) editor_label: String,
    pub(super) github_label: &'static str,
    pub(super) github_url: Option<String>,
}

fn can_open_with_default_program(path: &str) -> bool {
    let lowered = path.to_lowercase();
    !RESTRICTED_EXTENSIONS
        .iter()
        .any(|extension| lowered.ends_with(extension))
}

pub(super) fn file_menu(file: &MenuFile, is_on_disk: bool) -> Vec<MenuEntry> {
    if !is_on_disk {
        return vec![MenuEntry::item(MISSING_LABEL, None)];
    }
    vec![
        MenuEntry::item(REVEAL_LABEL, Some(FileAction::Reveal)),
        MenuEntry::item(&file.editor_label, Some(FileAction::OpenInExternalEditor)),
        MenuEntry::item(
            DEFAULT_PROGRAM_LABEL,
            can_open_with_default_program(&file.relative)
                .then_some(FileAction::OpenWithDefaultProgram),
        ),
        MenuEntry::Separator,
        MenuEntry::item(COPY_PATH_LABEL, Some(FileAction::Copy(file.full.clone()))),
        MenuEntry::item(
            COPY_RELATIVE_PATH_LABEL,
            Some(FileAction::Copy(normalize_path(&file.relative))),
        ),
        MenuEntry::Separator,
        MenuEntry::item(
            file.github_label,
            file.github_url.clone().map(FileAction::Open),
        ),
    ]
}

fn perform(action: FileAction, path: &Path, cx: &mut App) {
    match action {
        FileAction::Reveal => cx.reveal_path(path),
        FileAction::OpenInExternalEditor => open_in_external_editor(path, cx),
        FileAction::OpenWithDefaultProgram => cx.open_with_system(path),
        FileAction::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
        FileAction::Open(url) => cx.open_url(&url),
    }
}

fn github_url(state: &RepositoryState, file: &CommittedFileChange) -> Option<String> {
    let history = state.history();
    let [sha] = history.selection().shas() else {
        return None;
    };
    if history.is_local(sha) {
        return None;
    }
    let github = state.repository().github_repository.as_ref()?;
    commit_url(github, sha.as_str(), Some(&file.path))
}

pub(super) fn open(
    repository: &Entity<RepositoryState>,
    file: &CommittedFileChange,
    window: &Window,
    cx: &mut App,
) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the committed file context menu: {error}");
            return;
        }
    };
    let state = repository.read(cx);
    let path = absolute_path(state.repository().path.as_path(), &file.path);
    let target = MenuFile {
        relative: file.path.clone(),
        full: path.to_string_lossy().into_owned(),
        editor_label: editor_label(cx),
        github_label: view_on_github_label(state.repository()),
        github_url: github_url(state, file),
    };
    let probe = path.clone();
    let exists = cx.background_spawn(async move { probe.exists() });
    cx.spawn(async move |cx| {
        let entries = file_menu(&target, exists.await);
        let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the committed file context menu: {error}");
                return;
            }
        };
        let action = chosen
            .and_then(|index| entries.into_iter().nth(index))
            .and_then(|entry| match entry {
                MenuEntry::Item { action, .. } => action,
                MenuEntry::Separator => None,
            });
        if let Some(action) = action {
            cx.update(|cx| perform(action, &path, cx));
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::{FileAction, MenuEntry, MenuFile, file_menu};

    fn file(relative: &str) -> MenuFile {
        MenuFile {
            relative: relative.to_owned(),
            full: format!(r"C:\repo\{relative}"),
            editor_label: "Open in Visual Studio Code".to_owned(),
            github_label: "View on GitHub",
            github_url: None,
        }
    }

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Separator => "-".to_owned(),
                MenuEntry::Item { label, .. } => label.clone(),
            })
            .collect()
    }

    #[test]
    fn only_reports_a_missing_file() {
        let entries = file_menu(&file("gone.txt"), false);
        assert_eq!(
            entries,
            [MenuEntry::Item {
                label: "File does not exist on disk".to_owned(),
                action: None,
            }]
        );
    }

    #[test]
    fn lists_the_actions_of_a_file_on_disk() {
        let entries = file_menu(&file("src/app.exe"), true);
        assert_eq!(
            labels(&entries),
            [
                "Show in Explorer",
                "Open in Visual Studio Code",
                "Open with default program",
                "-",
                "Copy file path",
                "Copy relative file path",
                "-",
                "View on GitHub",
            ]
        );
        let default_program = entries.get(2);
        assert_eq!(
            default_program,
            Some(&MenuEntry::Item {
                label: "Open with default program".to_owned(),
                action: None,
            })
        );
        assert!(entries.contains(&MenuEntry::Item {
            label: "Copy relative file path".to_owned(),
            action: Some(FileAction::Copy(r"src\app.exe".to_owned())),
        }));
    }
}
