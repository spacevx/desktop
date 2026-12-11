use desktop_models::{AppFileStatusKind, WorkingDirectoryFileChange};
use desktop_win::context_menu::{Availability, Entry};

const GIT_SEPARATOR: char = '/';
const MAXIMUM_EXTENSION_ENTRIES: usize = 5;
const RESTRICTED_EXTENSIONS: [&str; 5] = [".cmd", ".exe", ".bat", ".sh", ".lnk"];
const DISCARD_ALL_LABEL: &str = "Discard all changes…";
const STASH_ALL_LABEL: &str = "Stash all changes";
const IGNORE_FILE_LABEL: &str = "Ignore file (add to .gitignore)";
const IGNORE_FOLDER_LABEL: &str = "Ignore folder (add to .gitignore)";
const INCLUDE_SELECTED_LABEL: &str = "Include selected files";
const EXCLUDE_SELECTED_LABEL: &str = "Exclude selected files";
const COPY_PATH_LABEL: &str = "Copy file path";
const COPY_RELATIVE_PATH_LABEL: &str = "Copy relative file path";
const COPY_PATHS_LABEL: &str = "Copy paths";
const COPY_RELATIVE_PATHS_LABEL: &str = "Copy relative paths";
const REVEAL_LABEL: &str = "Show in Explorer";
const EXTERNAL_EDITOR_LABEL: &str = "Open in external editor";
const DEFAULT_PROGRAM_LABEL: &str = "Open with default program";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuAction {
    CopyPaths,
    CopyRelativePaths,
    IncludeSelected,
    ExcludeSelected,
    RevealInExplorer,
    OpenWithDefaultProgram,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuEntry {
    Separator,
    Item {
        label: String,
        action: Option<MenuAction>,
    },
}

impl MenuEntry {
    fn disabled(label: impl Into<String>) -> Self {
        Self::Item {
            label: label.into(),
            action: None,
        }
    }

    fn enabled(label: &str, action: MenuAction) -> Self {
        Self::Item {
            label: label.to_owned(),
            action: Some(action),
        }
    }

    fn item(label: &str, action: Option<MenuAction>) -> Self {
        Self::Item {
            label: label.to_owned(),
            action,
        }
    }

    pub(super) fn native(&self) -> Entry {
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
    pub(super) path: String,
    kind: AppFileStatusKind,
}

impl MenuFile {
    pub(super) fn of(file: &WorkingDirectoryFileChange) -> Self {
        Self {
            path: file.path.clone(),
            kind: file.kind(),
        }
    }

    fn name(&self) -> &str {
        self.path.rsplit(GIT_SEPARATOR).next().unwrap_or(&self.path)
    }

    fn extension(&self) -> Option<&str> {
        let name = self.name();
        let dot = name.rfind('.').filter(|index| *index > 0)?;
        name.get(dot..)
    }

    fn has_directory(&self) -> bool {
        self.path.contains(GIT_SEPARATOR)
    }

    fn is_on_disk(&self) -> bool {
        self.kind != AppFileStatusKind::Deleted
    }

    fn can_open_with_default_program(&self) -> bool {
        let extension = self.extension().map(str::to_lowercase);
        !RESTRICTED_EXTENSIONS
            .iter()
            .any(|restricted| extension.as_deref() == Some(restricted))
    }
}

fn extensions(files: &[MenuFile]) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    for extension in files.iter().filter_map(MenuFile::extension) {
        if !found.contains(&extension) {
            found.push(extension);
        }
    }
    found.truncate(MAXIMUM_EXTENSION_ENTRIES);
    found
}

fn ignore_entries(files: &[MenuFile]) -> Vec<MenuEntry> {
    let mut entries = match files {
        [file] if file.has_directory() => vec![
            MenuEntry::disabled(IGNORE_FILE_LABEL),
            MenuEntry::disabled(IGNORE_FOLDER_LABEL),
        ],
        [_] | [] => vec![MenuEntry::disabled(IGNORE_FILE_LABEL)],
        [_, _, ..] => vec![MenuEntry::disabled(format!(
            "Ignore {} selected files (add to .gitignore)",
            files.len()
        ))],
    };
    entries.extend(extensions(files).into_iter().map(|extension| {
        MenuEntry::disabled(format!("Ignore all {extension} files (add to .gitignore)"))
    }));
    entries
}

fn selection_entries(files: &[MenuFile]) -> Vec<MenuEntry> {
    if files.len() > 1 {
        vec![
            MenuEntry::enabled(INCLUDE_SELECTED_LABEL, MenuAction::IncludeSelected),
            MenuEntry::enabled(EXCLUDE_SELECTED_LABEL, MenuAction::ExcludeSelected),
            MenuEntry::Separator,
            MenuEntry::enabled(COPY_PATHS_LABEL, MenuAction::CopyPaths),
            MenuEntry::enabled(COPY_RELATIVE_PATHS_LABEL, MenuAction::CopyRelativePaths),
        ]
    } else {
        vec![
            MenuEntry::enabled(COPY_PATH_LABEL, MenuAction::CopyPaths),
            MenuEntry::enabled(COPY_RELATIVE_PATH_LABEL, MenuAction::CopyRelativePaths),
        ]
    }
}

pub(super) fn file_menu(clicked: &MenuFile, files: &[MenuFile]) -> Vec<MenuEntry> {
    let discard = match files.len() {
        0 | 1 => "Discard changes…".to_owned(),
        count => format!("Discard {count} selected changes…"),
    };
    let can_open = clicked.is_on_disk() && clicked.can_open_with_default_program();
    let mut entries = vec![MenuEntry::disabled(discard), MenuEntry::Separator];
    entries.extend(ignore_entries(files));
    entries.push(MenuEntry::Separator);
    entries.extend(selection_entries(files));
    entries.extend([
        MenuEntry::Separator,
        MenuEntry::item(
            REVEAL_LABEL,
            clicked.is_on_disk().then_some(MenuAction::RevealInExplorer),
        ),
        MenuEntry::disabled(EXTERNAL_EDITOR_LABEL),
        MenuEntry::item(
            DEFAULT_PROGRAM_LABEL,
            can_open.then_some(MenuAction::OpenWithDefaultProgram),
        ),
    ]);
    entries
}

pub(super) fn header_menu() -> Vec<MenuEntry> {
    vec![
        MenuEntry::disabled(DISCARD_ALL_LABEL),
        MenuEntry::disabled(STASH_ALL_LABEL),
    ]
}

#[cfg(test)]
mod tests {
    use desktop_models::AppFileStatusKind;

    use super::{MenuAction, MenuEntry, MenuFile, file_menu};

    fn file(path: &str, kind: AppFileStatusKind) -> MenuFile {
        MenuFile {
            path: path.to_owned(),
            kind,
        }
    }

    fn labels(entries: &[MenuEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Separator => "---".to_owned(),
                MenuEntry::Item {
                    label,
                    action: Some(_),
                } => label.clone(),
                MenuEntry::Item {
                    label,
                    action: None,
                } => format!("({label})"),
            })
            .collect()
    }

    #[test]
    fn lists_the_entries_of_a_single_file_in_order() {
        let clicked = file("src/ui/app.rs", AppFileStatusKind::Modified);
        let entries = file_menu(&clicked, std::slice::from_ref(&clicked));
        assert_eq!(
            labels(&entries),
            [
                "(Discard changes…)",
                "---",
                "(Ignore file (add to .gitignore))",
                "(Ignore folder (add to .gitignore))",
                "(Ignore all .rs files (add to .gitignore))",
                "---",
                "Copy file path",
                "Copy relative file path",
                "---",
                "Show in Explorer",
                "(Open in external editor)",
                "Open with default program",
            ]
        );
    }

    #[test]
    fn leaves_out_the_folder_and_extension_entries_that_do_not_apply() {
        let clicked = file("LICENSE", AppFileStatusKind::Untracked);
        let entries = file_menu(&clicked, std::slice::from_ref(&clicked));
        assert_eq!(
            labels(&entries).get(2..5),
            Some(
                [
                    "(Ignore file (add to .gitignore))".to_owned(),
                    "---".to_owned(),
                    "Copy file path".to_owned(),
                ]
                .as_slice()
            )
        );
        let hidden = file(".gitignore", AppFileStatusKind::Modified);
        assert_eq!(hidden.extension(), None);
    }

    #[test]
    fn a_deleted_file_cannot_be_revealed_or_opened() {
        let clicked = file("docs/guide.md", AppFileStatusKind::Deleted);
        let entries = file_menu(&clicked, std::slice::from_ref(&clicked));
        let tail: Vec<String> = labels(&entries).into_iter().rev().take(3).collect();
        assert_eq!(
            tail,
            [
                "(Open with default program)",
                "(Open in external editor)",
                "(Show in Explorer)",
            ]
        );
    }

    #[test]
    fn executables_are_not_opened_with_the_default_program() {
        let clicked = file("tools/build.CMD", AppFileStatusKind::Modified);
        let entries = file_menu(&clicked, std::slice::from_ref(&clicked));
        assert_eq!(
            entries.last(),
            Some(&MenuEntry::disabled("Open with default program"))
        );
        assert!(entries.contains(&MenuEntry::enabled(
            "Show in Explorer",
            MenuAction::RevealInExplorer
        )));
    }

    #[test]
    fn lists_the_entries_of_several_files_in_order() {
        let files = [
            file("src/a.rs", AppFileStatusKind::Modified),
            file("src/b.rs", AppFileStatusKind::New),
            file("README.md", AppFileStatusKind::Modified),
        ];
        let entries = file_menu(files.first().unwrap(), &files);
        assert_eq!(
            labels(&entries),
            [
                "(Discard 3 selected changes…)",
                "---",
                "(Ignore 3 selected files (add to .gitignore))",
                "(Ignore all .rs files (add to .gitignore))",
                "(Ignore all .md files (add to .gitignore))",
                "---",
                "Include selected files",
                "Exclude selected files",
                "---",
                "Copy paths",
                "Copy relative paths",
                "---",
                "Show in Explorer",
                "(Open in external editor)",
                "Open with default program",
            ]
        );
    }

    #[test]
    fn offers_at_most_five_extensions() {
        let files: Vec<MenuFile> = ["a.1", "a.2", "a.3", "a.4", "a.5", "a.6"]
            .into_iter()
            .map(|path| file(path, AppFileStatusKind::Modified))
            .collect();
        let entries = file_menu(files.first().unwrap(), &files);
        let extension_entries = labels(&entries)
            .iter()
            .filter(|label| label.starts_with("(Ignore all"))
            .count();
        assert_eq!(extension_entries, 5);
    }
}
