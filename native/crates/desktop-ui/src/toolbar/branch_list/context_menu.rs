use desktop_models::{Branch, BranchKind};
use desktop_state::{AppState, BranchPopup, Popup, RepositoryState};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, AsyncApp, ClipboardItem, Entity, Window};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BranchAction {
    Rename(Branch),
    CopyName(String),
    Delete(Branch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuEntry {
    Separator,
    Item {
        label: &'static str,
        action: Option<BranchAction>,
    },
}

impl MenuEntry {
    fn native(&self) -> Entry {
        match self {
            Self::Separator => Entry::Separator,
            Self::Item { label, action } => Entry::Item {
                label: (*label).to_owned(),
                availability: match action {
                    Some(_) => Availability::Enabled,
                    None => Availability::Disabled,
                },
            },
        }
    }
}

pub(super) fn branch_menu(branch: &Branch) -> Vec<MenuEntry> {
    let rename = match branch.kind {
        BranchKind::Local => Some(BranchAction::Rename(branch.clone())),
        BranchKind::Remote => None,
    };
    vec![
        MenuEntry::Item {
            label: "Rename…",
            action: rename,
        },
        MenuEntry::Item {
            label: "Copy branch name",
            action: Some(BranchAction::CopyName(branch.name.as_str().to_owned())),
        },
        MenuEntry::Item {
            label: "Checkout in new worktree…",
            action: None,
        },
        MenuEntry::Separator,
        MenuEntry::Item {
            label: "Delete…",
            action: Some(BranchAction::Delete(branch.clone())),
        },
    ]
}

fn perform(action: BranchAction, repository: &Entity<RepositoryState>, cx: &mut App) {
    match action {
        BranchAction::Rename(branch) => {
            let popup = Popup::Branches(Box::new(BranchPopup::RenameBranch { branch }));
            AppState::global(cx).update(cx, |state, cx| state.show_popup(popup, cx));
        }
        BranchAction::CopyName(name) => cx.write_to_clipboard(ClipboardItem::new_string(name)),
        BranchAction::Delete(branch) => {
            repository.update(cx, |repository, cx| {
                repository.request_branch_deletion(branch, cx);
            });
        }
    }
}

fn run(
    owner: MenuOwner,
    entries: Vec<MenuEntry>,
    repository: &Entity<RepositoryState>,
    cx: &mut AsyncApp,
) {
    let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
    let chosen = match context_menu::show(owner, &native) {
        Ok(chosen) => chosen,
        Err(error) => {
            log::error!("cannot show the branch context menu: {error}");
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
        cx.update(|cx| perform(action, repository, cx));
    }
}

pub(super) fn open(
    branch: &Branch,
    repository: Entity<RepositoryState>,
    window: &Window,
    cx: &mut App,
) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the branch context menu: {error}");
            return;
        }
    };
    let entries = branch_menu(branch);
    cx.spawn(async move |cx| run(owner, entries, &repository, cx))
        .detach();
}

#[cfg(test)]
mod tests {
    use desktop_models::{Branch, BranchKind, BranchName, CommitSha};

    use super::{BranchAction, MenuEntry, branch_menu};

    fn branch(name: &str, kind: BranchKind) -> Branch {
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: None,
            tip: CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap(),
            kind,
            reference: format!("refs/heads/{name}"),
        }
    }

    fn labels(entries: &[MenuEntry]) -> Vec<&'static str> {
        entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Separator => "-",
                MenuEntry::Item { label, .. } => label,
            })
            .collect()
    }

    fn is_enabled(entries: &[MenuEntry], wanted: &str) -> bool {
        entries.iter().any(
            |entry| matches!(entry, MenuEntry::Item { label, action: Some(_) } if *label == wanted),
        )
    }

    #[test]
    fn lists_the_entries_of_desktop() {
        let entries = branch_menu(&branch("feature", BranchKind::Local));
        assert_eq!(
            labels(&entries),
            [
                "Rename…",
                "Copy branch name",
                "Checkout in new worktree…",
                "-",
                "Delete…"
            ]
        );
        assert!(entries.contains(&MenuEntry::Item {
            label: "Copy branch name",
            action: Some(BranchAction::CopyName("feature".to_owned())),
        }));
    }

    #[test]
    fn only_local_branches_can_be_renamed() {
        let local = branch_menu(&branch("feature", BranchKind::Local));
        let remote = branch_menu(&branch("origin/feature", BranchKind::Remote));
        assert!(is_enabled(&local, "Rename…"));
        assert!(!is_enabled(&remote, "Rename…"));
        assert!(is_enabled(&remote, "Delete…"));
        assert!(!is_enabled(&local, "Checkout in new worktree…"));
    }
}
