use desktop_models::{Commit, CommitData, CommitIdentity, CommitSha};
use desktop_state::{CommitLocation, RewriteAvailability};
use desktop_win::context_menu::Availability;

use super::{CommitAction, MenuCommit, MenuEntry, multiple_commits_menu, single_commit_menu};

const GITHUB_URL: &str = "https://github.com/o/r/commit/7cd6640";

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

fn target(commit: &Commit, row: usize, is_local: bool, local: usize) -> MenuCommit<'_> {
    MenuCommit {
        commit,
        row,
        is_local,
        local_commit_count: local,
        github_label: "View on GitHub",
        github_url: Some(GITHUB_URL.to_owned()),
        unpushed_tags: vec!["v2".to_owned()],
        cherry_pick: Availability::Enabled,
        rewrite: AVAILABLE,
    }
}

const AVAILABLE: RewriteAvailability = RewriteAvailability {
    is_operation_in_progress: false,
    is_history_mode: true,
};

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
    let entries = single_commit_menu(&target(&commit, 0, true, 2));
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
        action_of(&entries, "Amend commit…"),
        Some(&CommitAction::Amend(CommitLocation::Local))
    );
    assert_eq!(
        action_of(&entries, "Undo commit…"),
        Some(&CommitAction::Undo)
    );
    assert_eq!(action_of(&entries, "Reset to commit…"), None);
    assert_eq!(action_of(&entries, "Checkout commit"), None);
    assert_eq!(
        action_of(&entries, "Reorder commit"),
        Some(&CommitAction::Reorder)
    );
    assert_eq!(
        action_of(&entries, "Revert changes in commit"),
        Some(&CommitAction::Revert)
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
fn amends_a_pushed_newest_commit_without_offering_undo() {
    let commit = commit(&[]);
    let entries = single_commit_menu(&target(&commit, 0, false, 0));
    assert_eq!(
        action_of(&entries, "Amend commit…"),
        Some(&CommitAction::Amend(CommitLocation::Pushed))
    );
    assert!(!labels(&entries).contains(&"Undo commit…".to_owned()));
}

#[test]
fn resets_up_to_the_first_pushed_commit() {
    let commit = commit(&[]);
    let local_parent = single_commit_menu(&target(&commit, 1, true, 2));
    assert_eq!(
        action_of(&local_parent, "Reset to commit…"),
        Some(&CommitAction::Reset)
    );
    assert_eq!(
        action_of(&local_parent, "Checkout commit"),
        Some(&CommitAction::Checkout)
    );
    let first_pushed = single_commit_menu(&target(&commit, 2, false, 2));
    assert_eq!(
        action_of(&first_pushed, "Reset to commit…"),
        Some(&CommitAction::Reset)
    );
    let older = single_commit_menu(&target(&commit, 3, false, 2));
    assert_eq!(action_of(&older, "Reset to commit…"), None);
    assert_eq!(
        action_of(&older, "Checkout commit"),
        Some(&CommitAction::Checkout)
    );
    assert!(!labels(&older).contains(&"Amend commit…".to_owned()));
}

#[test]
fn copies_every_tag_and_links_a_pushed_commit() {
    let commit = commit(&["v1", "latest"]);
    let entries = single_commit_menu(&target(&commit, 3, false, 0));
    assert!(labels(&entries).contains(&"Delete tag…".to_owned()));
    assert_eq!(
        action_of(&entries, "Copy tags"),
        Some(&CommitAction::Copy("v1 latest".to_owned()))
    );
    assert_eq!(
        action_of(&entries, "View on GitHub"),
        Some(&CommitAction::Open(GITHUB_URL.to_owned()))
    );
}

#[test]
fn offers_cherry_pick_squash_and_reorder_for_several_commits() {
    let entries = multiple_commits_menu(3, 2, Availability::Enabled, AVAILABLE);
    assert_eq!(
        action_of(&entries, "Cherry-pick 3 commits…"),
        Some(&CommitAction::CherryPick)
    );
    assert_eq!(
        action_of(&entries, "Squash 3 commits…"),
        Some(&CommitAction::Squash { row: 2 })
    );
}

#[test]
fn disables_cherry_pick_during_an_operation() {
    let commit = commit(&[]);
    let mut busy = target(&commit, 1, true, 2);
    busy.cherry_pick = Availability::Disabled;
    assert_eq!(
        action_of(&single_commit_menu(&busy), "Cherry-pick commit…"),
        None
    );
    assert_eq!(
        action_of(
            &single_commit_menu(&target(&commit, 1, true, 2)),
            "Cherry-pick commit…"
        ),
        Some(&CommitAction::CherryPick)
    );
}

#[test]
fn offers_to_squash_and_reorder_several_commits() {
    let entries = multiple_commits_menu(3, 2, Availability::Disabled, AVAILABLE);
    assert_eq!(
        labels(&entries),
        [
            "Cherry-pick 3 commits…",
            "Squash 3 commits…",
            "Reorder 3 commits…"
        ]
    );
    assert_eq!(action_of(&entries, "Cherry-pick 3 commits…"), None);
    assert_eq!(
        action_of(&entries, "Squash 3 commits…"),
        Some(&CommitAction::Squash { row: 2 })
    );
    assert_eq!(
        action_of(&entries, "Reorder 3 commits…"),
        Some(&CommitAction::Reorder)
    );
}

#[test]
fn disables_squash_and_reorder_during_an_operation() {
    let busy = RewriteAvailability {
        is_operation_in_progress: true,
        is_history_mode: true,
    };
    let entries = multiple_commits_menu(2, 0, Availability::Disabled, busy);
    assert!(
        entries
            .iter()
            .all(|entry| matches!(entry, MenuEntry::Item { action: None, .. }))
    );
    let fix = commit(&[]);
    let mut single = target(&fix, 1, true, 2);
    single.rewrite = busy;
    assert_eq!(
        action_of(&single_commit_menu(&single), "Reorder commit"),
        None
    );
}

#[test]
fn offers_to_create_a_branch_or_a_tag_and_to_delete_an_unpushed_tag() {
    let unpushed = commit(&["v2"]);
    let entries = single_commit_menu(&target(&unpushed, 1, true, 2));
    assert_eq!(
        action_of(&entries, "Create branch from commit"),
        Some(&CommitAction::CreateBranch)
    );
    assert_eq!(
        action_of(&entries, "Create Tag…"),
        Some(&CommitAction::CreateTag)
    );
    assert_eq!(
        action_of(&entries, "Delete tag v2"),
        Some(&CommitAction::DeleteTag("v2".to_owned()))
    );
    let pushed = commit(&["v1"]);
    let entries = single_commit_menu(&target(&pushed, 1, false, 0));
    assert_eq!(action_of(&entries, "Delete tag v1"), None);
}
