mod comparison;
mod dispatch;

use desktop_models::Commit;
use desktop_state::{
    CommitLocation, RepositoryState, RewriteAvailability, SelectionGesture, commit_url,
    view_on_github_label,
};
use desktop_win::context_menu::{Availability, Entry};
use gpui_kit::{App, Entity, Window};

use super::{commit_drag, commit_list};

const TAG_SEPARATOR: &str = " ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CommitAction {
    Copy(String),
    Open(String),
    Amend(CommitLocation),
    Undo,
    Reset,
    Checkout,
    Revert,
    CreateBranch,
    CreateTag,
    DeleteTag(String),
    CherryPick,
    Squash { row: usize },
    Reorder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuEntry {
    Separator,
    Item {
        label: String,
        action: Option<CommitAction>,
    },
}

impl MenuEntry {
    fn disabled(label: impl Into<String>) -> Self {
        Self::Item {
            label: label.into(),
            action: None,
        }
    }

    fn available_when(label: String, availability: Availability, action: CommitAction) -> Self {
        Self::Item {
            label,
            action: match availability {
                Availability::Enabled => Some(action),
                Availability::Disabled => None,
            },
        }
    }

    fn enabled_when(label: &str, is_enabled: bool, action: CommitAction) -> Self {
        Self::Item {
            label: label.to_owned(),
            action: is_enabled.then_some(action),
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

pub(super) struct MenuCommit<'a> {
    pub(super) commit: &'a Commit,
    pub(super) row: usize,
    pub(super) is_local: bool,
    pub(super) local_commit_count: usize,
    pub(super) github_label: &'static str,
    pub(super) github_url: Option<String>,
    pub(super) unpushed_tags: Vec<String>,
    pub(super) cherry_pick: Availability,
    pub(super) rewrite: RewriteAvailability,
}

impl MenuCommit<'_> {
    const fn location(&self) -> CommitLocation {
        if self.is_local {
            CommitLocation::Local
        } else {
            CommitLocation::Pushed
        }
    }

    const fn can_be_reset_to(&self) -> bool {
        self.row > 0 && self.row <= self.local_commit_count
    }
}

fn delete_tags_entry(tags: &[String], unpushed_tags: &[String]) -> Option<MenuEntry> {
    match tags {
        [] => None,
        [tag] => Some(MenuEntry::enabled_when(
            &format!("Delete tag {tag}"),
            unpushed_tags.contains(tag),
            CommitAction::DeleteTag(tag.clone()),
        )),
        [_, _, ..] => Some(MenuEntry::disabled("Delete tag…")),
    }
}

fn head_entries(target: &MenuCommit<'_>) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if target.row == 0 {
        let amend = CommitAction::Amend(target.location());
        entries.push(MenuEntry::enabled_when("Amend commit…", true, amend));
        if target.is_local {
            entries.push(MenuEntry::enabled_when(
                "Undo commit…",
                true,
                CommitAction::Undo,
            ));
        }
    }
    entries
}

fn operation_entries(target: &MenuCommit<'_>) -> [MenuEntry; 4] {
    [
        MenuEntry::enabled_when(
            "Reset to commit…",
            target.can_be_reset_to(),
            CommitAction::Reset,
        ),
        MenuEntry::enabled_when("Checkout commit", target.row > 0, CommitAction::Checkout),
        MenuEntry::enabled_when(
            "Reorder commit",
            target.rewrite.can_reorder(),
            CommitAction::Reorder,
        ),
        MenuEntry::enabled_when("Revert changes in commit", true, CommitAction::Revert),
    ]
}

pub(super) fn single_commit_menu(target: &MenuCommit<'_>) -> Vec<MenuEntry> {
    let tags = &target.commit.tags;
    let mut entries = head_entries(target);
    entries.extend(operation_entries(target));
    entries.extend([
        MenuEntry::Separator,
        MenuEntry::enabled_when(
            "Create branch from commit",
            true,
            CommitAction::CreateBranch,
        ),
        MenuEntry::enabled_when("Create Tag…", true, CommitAction::CreateTag),
    ]);
    if let Some(delete) = delete_tags_entry(tags, &target.unpushed_tags) {
        entries.extend([MenuEntry::Separator, delete]);
    }
    let copy_tags = if tags.len() > 1 {
        "Copy tags"
    } else {
        "Copy tag"
    };
    let github = target.github_url.clone().filter(|_| !target.is_local);
    entries.extend([
        MenuEntry::available_when(
            "Cherry-pick commit…".to_owned(),
            target.cherry_pick,
            CommitAction::CherryPick,
        ),
        MenuEntry::Separator,
        MenuEntry::Item {
            label: "Copy SHA".to_owned(),
            action: Some(CommitAction::Copy(target.commit.sha.as_str().to_owned())),
        },
        MenuEntry::Item {
            label: copy_tags.to_owned(),
            action: (!tags.is_empty()).then(|| CommitAction::Copy(tags.join(TAG_SEPARATOR))),
        },
        MenuEntry::Item {
            label: target.github_label.to_owned(),
            action: github.map(CommitAction::Open),
        },
    ]);
    entries
}

pub(super) fn multiple_commits_menu(
    count: usize,
    row: usize,
    cherry_pick: Availability,
    rewrite: RewriteAvailability,
) -> Vec<MenuEntry> {
    vec![
        MenuEntry::available_when(
            format!("Cherry-pick {count} commits…"),
            cherry_pick,
            CommitAction::CherryPick,
        ),
        MenuEntry::enabled_when(
            &format!("Squash {count} commits…"),
            rewrite.can_squash(),
            CommitAction::Squash { row },
        ),
        MenuEntry::enabled_when(
            &format!("Reorder {count} commits…"),
            rewrite.can_reorder(),
            CommitAction::Reorder,
        ),
    ]
}

fn cherry_pick_availability(state: &RepositoryState) -> Availability {
    if state.multi_commit_operation().is_some() {
        Availability::Disabled
    } else {
        Availability::Enabled
    }
}

pub(super) fn open(
    repository: &Entity<RepositoryState>,
    row: usize,
    window: &Window,
    cx: &mut App,
) {
    let is_selected = repository.read(cx).history().selected_rows().contains(&row);
    if !is_selected {
        commit_list::click_row(repository, row, SelectionGesture::Replace, cx);
    }
    let state = repository.read(cx);
    let history = state.history();
    let Some(commit) = history.commit_at(row) else {
        return;
    };
    let selected_count = history.selection().shas().len();
    let cherry_pick = cherry_pick_availability(state);
    let rewrite = commit_drag::availability(state);
    let entries = if selected_count > 1 {
        multiple_commits_menu(selected_count, row, cherry_pick, rewrite)
    } else {
        let model = state.repository();
        let target = MenuCommit {
            commit,
            row,
            is_local: history.is_local(&commit.sha),
            local_commit_count: history.local_commit_shas().len(),
            github_label: view_on_github_label(model),
            github_url: model
                .github_repository
                .as_ref()
                .and_then(|github| commit_url(github, commit.sha.as_str(), None)),
            unpushed_tags: state.tags_to_push(),
            cherry_pick,
            rewrite,
        };
        single_commit_menu(&target)
    };
    let entries = comparison::restrict(entries, &state.compare().form);
    let commit = Commit::clone(commit);
    dispatch::show(entries, commit, repository.clone(), window, cx);
}

#[cfg(test)]
mod tests;
