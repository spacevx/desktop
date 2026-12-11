use desktop_models::{AppFileStatusKind, WorkingDirectoryFileChange};
use desktop_win::context_menu::{Availability, Entry};

const GIT_SEPARATOR: char = '/';
const MAXIMUM_EXTENSION_ENTRIES: usize = 5;
const RESTRICTED_EXTENSIONS: [&str; 5] = [".cmd", ".exe", ".bat", ".sh", ".lnk"];
const DISCARD_ALL_LABEL: &str = "Discard all changes…";
const STASH_ALL_LABEL: &str = "Stash all changes";
const CONFIRM_STASH_ALL_LABEL: &str = "Stash all changes…";
const IGNORE_FILE_LABEL: &str = "Ignore file (add to .gitignore)";
const IGNORE_FOLDER_LABEL: &str = "Ignore folder (add to .gitignore)";
const INCLUDE_SELECTED_LABEL: &str = "Include selected files";
const EXCLUDE_SELECTED_LABEL: &str = "Exclude selected files";
const COPY_PATH_LABEL: &str = "Copy file path";
const COPY_RELATIVE_PATH_LABEL: &str = "Copy relative file path";
const COPY_PATHS_LABEL: &str = "Copy paths";
const COPY_RELATIVE_PATHS_LABEL: &str = "Copy relative paths";
const REVEAL_LABEL: &str = "Show in Explorer";
const DEFAULT_PROGRAM_LABEL: &str = "Open with default program";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuAction {
    CopyPaths,
    CopyRelativePaths,
    IncludeSelected,
    ExcludeSelected,
    RevealInExplorer,
    OpenInExternalEditor,
    OpenWithDefaultProgram,
    DiscardSelected,
    DiscardAll,
    StashAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DiscardPrompt {
    Ask,
    Skip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HeaderContext {
    pub(super) has_changes: bool,
    pub(super) can_stash: bool,
    pub(super) has_stash: bool,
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

fn discard_label(count: usize, prompt: DiscardPrompt) -> String {
    let label = match count {
        0 | 1 => "Discard changes".to_owned(),
        count => format!("Discard {count} selected changes"),
    };
    match prompt {
        DiscardPrompt::Ask => format!("{label}…"),
        DiscardPrompt::Skip => label,
    }
}

pub(super) fn file_menu(
    clicked: &MenuFile,
    files: &[MenuFile],
    prompt: DiscardPrompt,
    editor_label: &str,
) -> Vec<MenuEntry> {
    let discard = MenuEntry::Item {
        label: discard_label(files.len(), prompt),
        action: Some(MenuAction::DiscardSelected),
    };
    let can_open = clicked.is_on_disk() && clicked.can_open_with_default_program();
    let mut entries = vec![discard, MenuEntry::Separator];
    entries.extend(ignore_entries(files));
    entries.push(MenuEntry::Separator);
    entries.extend(selection_entries(files));
    entries.extend([
        MenuEntry::Separator,
        MenuEntry::item(
            REVEAL_LABEL,
            clicked.is_on_disk().then_some(MenuAction::RevealInExplorer),
        ),
        MenuEntry::item(
            editor_label,
            clicked
                .is_on_disk()
                .then_some(MenuAction::OpenInExternalEditor),
        ),
        MenuEntry::item(
            DEFAULT_PROGRAM_LABEL,
            can_open.then_some(MenuAction::OpenWithDefaultProgram),
        ),
    ]);
    entries
}

pub(super) fn header_menu(context: HeaderContext) -> Vec<MenuEntry> {
    let stash_label = if context.has_stash {
        CONFIRM_STASH_ALL_LABEL
    } else {
        STASH_ALL_LABEL
    };
    vec![
        MenuEntry::item(
            DISCARD_ALL_LABEL,
            context.has_changes.then_some(MenuAction::DiscardAll),
        ),
        MenuEntry::item(
            stash_label,
            context.can_stash.then_some(MenuAction::StashAll),
        ),
    ]
}

#[cfg(test)]
mod tests;
