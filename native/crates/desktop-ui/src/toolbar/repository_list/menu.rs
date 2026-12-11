use desktop_models::Repository;
use desktop_state::{AppState, Foldout, Popup, WorktreePopup};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, ClipboardItem, Window};

use crate::integrations::{editor_label, open_in_external_editor, open_in_shell, shell_label};

const REVEAL_LABEL: &str = "Show in Explorer";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction {
    ShowWorktrees,
    NewWorktree,
    CopyName,
    CopyPath,
    OpenInShell,
    ShowInExplorer,
    OpenInExternalEditor,
    Remove,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MenuEntry {
    Separator,
    Item {
        label: String,
        action: Option<MenuAction>,
    },
}

impl MenuEntry {
    fn item(label: impl Into<String>, action: Option<MenuAction>) -> Self {
        Self::Item {
            label: label.into(),
            action,
        }
    }

    fn native(&self) -> Entry {
        match self {
            Self::Separator => Entry::Separator,
            Self::Item { label, action } => Entry::Item {
                label: label.clone(),
                availability: if action.is_some() {
                    Availability::Enabled
                } else {
                    Availability::Disabled
                },
            },
        }
    }
}

struct MenuLabels {
    shell: String,
    editor: String,
}

fn when_present(repository: &Repository, action: MenuAction) -> Option<MenuAction> {
    (!repository.is_missing).then_some(action)
}

fn alias_entries(repository: &Repository) -> Vec<MenuEntry> {
    let verb = if repository.alias.is_some() {
        "Change"
    } else {
        "Create"
    };
    let mut entries = vec![MenuEntry::item(format!("{verb} alias"), None)];
    if repository.alias.is_some() {
        entries.push(MenuEntry::item("Remove alias", None));
    }
    entries
}

fn menu_entries(repository: &Repository, labels: MenuLabels) -> Vec<MenuEntry> {
    let mut entries = alias_entries(repository);
    entries.extend([
        MenuEntry::item("Show worktrees", Some(MenuAction::ShowWorktrees)),
        MenuEntry::item("New worktree…", Some(MenuAction::NewWorktree)),
    ]);
    if !repository.is_missing {
        entries.push(MenuEntry::item("Repository settings…", None));
    }
    entries.extend([
        MenuEntry::item("Copy repo name", Some(MenuAction::CopyName)),
        MenuEntry::item("Copy repo path", Some(MenuAction::CopyPath)),
        MenuEntry::Separator,
        MenuEntry::item("View on GitHub", None),
        MenuEntry::item(
            labels.shell,
            when_present(repository, MenuAction::OpenInShell),
        ),
        MenuEntry::item(
            REVEAL_LABEL,
            when_present(repository, MenuAction::ShowInExplorer),
        ),
        MenuEntry::item(
            labels.editor,
            when_present(repository, MenuAction::OpenInExternalEditor),
        ),
        MenuEntry::Separator,
        MenuEntry::item("Remove…", Some(MenuAction::Remove)),
    ]);
    entries
}

fn select_and_show(repository: &Repository, popup: Option<Popup>, cx: &mut App) {
    let id = repository.id;
    AppState::global(cx).update(cx, |state, cx| {
        state.select_repository(id, cx);
        match popup {
            Some(popup) => state.show_popup(popup, cx),
            None => state.show_foldout(Foldout::Worktree, cx),
        }
    });
}

fn remove(repository: &Repository, cx: &mut App) {
    let id = repository.id;
    AppState::global(cx).update(cx, |state, cx| {
        if repository.is_missing {
            state.remove_repository(id, cx);
        } else {
            let repository = Box::new(repository.clone());
            state.show_popup(Popup::RemoveRepository { repository }, cx);
        }
    });
}

fn perform(action: MenuAction, repository: &Repository, cx: &mut App) {
    let path = repository.path.as_path();
    match action {
        MenuAction::ShowWorktrees => select_and_show(repository, None, cx),
        MenuAction::NewWorktree => {
            let popup = WorktreePopup::Add {
                initial_branch_name: None,
            };
            select_and_show(repository, Some(Popup::Worktree(Box::new(popup))), cx);
        }
        MenuAction::CopyName => {
            cx.write_to_clipboard(ClipboardItem::new_string(repository.name().clone()));
        }
        MenuAction::CopyPath => cx.write_to_clipboard(ClipboardItem::new_string(
            path.to_string_lossy().into_owned(),
        )),
        MenuAction::OpenInShell => open_in_shell(path, cx),
        MenuAction::ShowInExplorer => cx.open_with_system(path),
        MenuAction::OpenInExternalEditor => open_in_external_editor(path, cx),
        MenuAction::Remove => remove(repository, cx),
    }
}

pub(in crate::toolbar) fn open(repository: Repository, window: &Window, cx: &mut App) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the repository context menu: {error}");
            return;
        }
    };
    let labels = MenuLabels {
        shell: shell_label(cx),
        editor: editor_label(cx),
    };
    let entries = menu_entries(&repository, labels);
    let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the repository context menu: {error}");
                return;
            }
        };
        let action = chosen
            .and_then(|index| entries.get(index))
            .and_then(|entry| match entry {
                MenuEntry::Item { action, .. } => *action,
                MenuEntry::Separator => None,
            });
        if let Some(action) = action {
            cx.update(|cx| perform(action, &repository, cx));
        }
    })
    .detach();
}

#[cfg(test)]
mod tests;
