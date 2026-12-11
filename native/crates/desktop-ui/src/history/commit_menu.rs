use desktop_models::Commit;
use desktop_state::{RepositoryState, SelectionGesture, commit_url, view_on_github_label};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, ClipboardItem, Entity, Window};

use super::commit_list;

const TAG_SEPARATOR: &str = " ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CommitAction {
    Copy(String),
    Open(String),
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
    pub(super) github_label: &'static str,
    pub(super) github_url: Option<String>,
}

fn delete_tags_entry(tags: &[String]) -> Option<MenuEntry> {
    match tags {
        [] => None,
        [tag] => Some(MenuEntry::disabled(format!("Delete tag {tag}"))),
        [_, _, ..] => Some(MenuEntry::disabled("Delete tag…")),
    }
}

fn head_entries(target: &MenuCommit<'_>) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if target.row == 0 {
        entries.push(MenuEntry::disabled("Amend commit…"));
        if target.is_local {
            entries.push(MenuEntry::disabled("Undo commit…"));
        }
    }
    entries
}

pub(super) fn single_commit_menu(target: &MenuCommit<'_>) -> Vec<MenuEntry> {
    let tags = &target.commit.tags;
    let mut entries = head_entries(target);
    entries.extend([
        MenuEntry::disabled("Reset to commit…"),
        MenuEntry::disabled("Checkout commit"),
        MenuEntry::disabled("Reorder commit"),
        MenuEntry::disabled("Revert changes in commit"),
        MenuEntry::Separator,
        MenuEntry::disabled("Create branch from commit"),
        MenuEntry::disabled("Create Tag…"),
    ]);
    if let Some(delete) = delete_tags_entry(tags) {
        entries.extend([MenuEntry::Separator, delete]);
    }
    let copy_tags = if tags.len() > 1 {
        "Copy tags"
    } else {
        "Copy tag"
    };
    let github = target.github_url.clone().filter(|_| !target.is_local);
    entries.extend([
        MenuEntry::disabled("Cherry-pick commit…"),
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

pub(super) fn multiple_commits_menu(count: usize) -> Vec<MenuEntry> {
    vec![
        MenuEntry::disabled(format!("Cherry-pick {count} commits…")),
        MenuEntry::disabled(format!("Squash {count} commits…")),
        MenuEntry::disabled(format!("Reorder {count} commits…")),
    ]
}

fn show(entries: Vec<MenuEntry>, window: &Window, cx: &mut App) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the commit context menu: {error}");
            return;
        }
    };
    let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the commit context menu: {error}");
                return;
            }
        };
        let action = chosen
            .and_then(|index| entries.into_iter().nth(index))
            .and_then(|entry| match entry {
                MenuEntry::Item { action, .. } => action,
                MenuEntry::Separator => None,
            });
        match action {
            Some(CommitAction::Copy(text)) => {
                cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
            }
            Some(CommitAction::Open(url)) => cx.update(|cx| cx.open_url(&url)),
            None => {}
        }
    })
    .detach();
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
    let entries = if selected_count > 1 {
        multiple_commits_menu(selected_count)
    } else {
        let model = state.repository();
        let target = MenuCommit {
            commit,
            row,
            is_local: history.is_local(&commit.sha),
            github_label: view_on_github_label(model),
            github_url: model
                .github_repository
                .as_ref()
                .and_then(|github| commit_url(github, commit.sha.as_str(), None)),
        };
        single_commit_menu(&target)
    };
    show(entries, window, cx);
}

#[cfg(test)]
mod tests {
    use desktop_models::{Commit, CommitData, CommitIdentity, CommitSha};

    use super::{CommitAction, MenuCommit, MenuEntry, multiple_commits_menu, single_commit_menu};

    fn commit(tags: &[&str]) -> Commit {
        let identity = CommitIdentity::parse("Mona <mona@example.com> 1475670580 +0000").unwrap();
        Commit::from(CommitData {
            sha: CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap(),
            short_sha: "7cd6640".to_owned(),
            summary: "Fix".to_owned(),
            body: String::new(),
            author: identity.clone(),
            committer: identity,
            parent_shas: Vec::new(),
            trailers: Vec::new(),
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        })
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

    fn action_of<'a>(entries: &'a [MenuEntry], wanted: &str) -> Option<&'a CommitAction> {
        entries.iter().find_map(|entry| match entry {
            MenuEntry::Item { label, action } if label == wanted => action.as_ref(),
            MenuEntry::Item { .. } | MenuEntry::Separator => None,
        })
    }

    #[test]
    fn lists_the_entries_of_the_newest_local_commit() {
        let commit = commit(&[]);
        let target = MenuCommit {
            commit: &commit,
            row: 0,
            is_local: true,
            github_label: "View on GitHub",
            github_url: Some("https://github.com/o/r/commit/7cd6640".to_owned()),
        };
        let entries = single_commit_menu(&target);
        assert_eq!(
            labels(&entries),
            [
                "Amend commit…",
                "Undo commit…",
                "Reset to commit…",
                "Checkout commit",
                "Reorder commit",
                "Revert changes in commit",
                "-",
                "Create branch from commit",
                "Create Tag…",
                "Cherry-pick commit…",
                "-",
                "Copy SHA",
                "Copy tag",
                "View on GitHub",
            ]
        );
        assert_eq!(
            action_of(&entries, "Copy SHA"),
            Some(&CommitAction::Copy(
                "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c".to_owned()
            ))
        );
        assert_eq!(action_of(&entries, "Copy tag"), None);
        assert_eq!(action_of(&entries, "View on GitHub"), None);
    }

    #[test]
    fn copies_every_tag_and_links_a_pushed_commit() {
        let commit = commit(&["v1", "latest"]);
        let target = MenuCommit {
            commit: &commit,
            row: 3,
            is_local: false,
            github_label: "View on GitHub",
            github_url: Some("https://github.com/o/r/commit/7cd6640".to_owned()),
        };
        let entries = single_commit_menu(&target);
        assert!(labels(&entries).contains(&"Delete tag…".to_owned()));
        assert!(!labels(&entries).contains(&"Amend commit…".to_owned()));
        assert_eq!(
            action_of(&entries, "Copy tags"),
            Some(&CommitAction::Copy("v1 latest".to_owned()))
        );
        assert_eq!(
            action_of(&entries, "View on GitHub"),
            Some(&CommitAction::Open(
                "https://github.com/o/r/commit/7cd6640".to_owned()
            ))
        );
    }

    #[test]
    fn offers_only_disabled_actions_for_several_commits() {
        let entries = multiple_commits_menu(3);
        assert_eq!(
            labels(&entries),
            [
                "Cherry-pick 3 commits…",
                "Squash 3 commits…",
                "Reorder 3 commits…"
            ]
        );
        assert!(
            entries
                .iter()
                .all(|entry| matches!(entry, MenuEntry::Item { action: None, .. }))
        );
    }
}
