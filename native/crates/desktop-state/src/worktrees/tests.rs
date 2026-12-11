use std::{
    fs,
    path::{Path, PathBuf},
};

use desktop_git::{AddWorktreeOptions, WorktreeRemoval, list_worktrees};
use desktop_models::{
    Branch, BranchKind, BranchName, CommitSha, Repository, RepositoryPath, WorktreeEntry,
    WorktreeKind,
};
use desktop_storage::{
    Database,
    repositories::{self, NewRepository},
};
use futures_lite::future::block_on;

use super::{
    WorktreeDropdown, WorktreeDropdownVisibility, WorktreeFailure, WorktreeGroupKind,
    add_worktree_and_switch, add_worktree_options, can_rename_worktree, delete_worktree_folder,
    effective_branch_name, group_worktrees, is_still_missing, move_worktree_folder,
    renamed_worktree_path, switch_worktree, worktree_dropdown, worktree_tooltip,
};
use crate::{Foldout, StateError, Storage, test_support::TestRepository};

fn entry(path: &str, kind: WorktreeKind, branch: Option<&str>) -> WorktreeEntry {
    WorktreeEntry {
        path: PathBuf::from(path),
        head: "89abcdef0123456789abcdef0123456789abcdef".to_owned(),
        branch: branch.map(str::to_owned),
        is_detached: branch.is_none(),
        kind,
        is_locked: false,
        is_prunable: false,
    }
}

fn branch(name: &str, kind: BranchKind) -> Branch {
    let reference = match kind {
        BranchKind::Local => format!("refs/heads/{name}"),
        BranchKind::Remote => format!("refs/remotes/{name}"),
    };
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: CommitSha::new("89abcdef0123456789abcdef0123456789abcdef").unwrap(),
        kind,
        reference,
    }
}

#[test]
fn shows_the_dropdown_for_several_worktrees_or_while_open() {
    let automatic = WorktreeDropdownVisibility::WhenSeveral;
    assert_eq!(
        worktree_dropdown(1, None, automatic),
        WorktreeDropdown::Hidden
    );
    assert_eq!(
        worktree_dropdown(2, None, automatic),
        WorktreeDropdown::Shown
    );
    let open = Some(Foldout::Worktree);
    assert_eq!(
        worktree_dropdown(1, open, automatic),
        WorktreeDropdown::Shown
    );
    let other = Some(Foldout::Branch);
    assert_eq!(
        worktree_dropdown(1, other, automatic),
        WorktreeDropdown::Hidden
    );
    let always = WorktreeDropdownVisibility::Always;
    assert_eq!(worktree_dropdown(0, None, always), WorktreeDropdown::Shown);
}

#[test]
fn groups_the_main_worktree_before_the_linked_ones() {
    let worktrees = [
        entry(r"C:\work\main", WorktreeKind::Main, Some("refs/heads/main")),
        entry(r"C:\work\one", WorktreeKind::Linked, Some("refs/heads/one")),
        entry(r"C:\work\two", WorktreeKind::Linked, None),
    ];
    let groups = group_worktrees(&worktrees);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].kind, WorktreeGroupKind::Main);
    assert_eq!(groups[0].kind.label(), "Main worktree");
    assert_eq!(groups[1].kind.label(), "Linked worktrees");
    assert_eq!(groups[1].worktrees.len(), 2);
    assert_eq!(group_worktrees(&worktrees[..1]).len(), 1);
}

#[test]
fn describes_a_worktree_in_its_tooltip() {
    let mut worktree = entry(r"C:\work\one", WorktreeKind::Linked, Some("refs/heads/one"));
    assert_eq!(
        worktree_tooltip(&worktree),
        "Name: one\nPath: C:\\work\\one\nBranch: one"
    );
    worktree.branch = None;
    worktree.is_prunable = true;
    assert_eq!(
        worktree_tooltip(&worktree),
        "Name: one (missing)\nPath: C:\\work\\one\nCommit: 89abcdef0123456789abcdef0123456789abcdef"
    );
}

#[test]
fn falls_back_to_the_sanitized_worktree_name_for_the_branch() {
    assert_eq!(effective_branch_name("", "my worktree"), "my-worktree");
    assert_eq!(effective_branch_name("topic", "my worktree"), "topic");
}

#[test]
fn chooses_how_to_check_out_the_branch_of_a_new_worktree() {
    let branches = [
        branch("local", BranchKind::Local),
        branch("origin/remote", BranchKind::Remote),
    ];
    let local = add_worktree_options("local", &branches);
    assert_eq!(local.create_branch, None);
    assert_eq!(local.commitish.as_deref(), Some("local"));
    let remote = add_worktree_options("origin/remote", &branches);
    assert_eq!(remote.create_branch.as_deref(), Some("remote"));
    assert_eq!(
        remote.commitish.as_deref(),
        Some("refs/remotes/origin/remote")
    );
    let new = add_worktree_options("fresh", &branches);
    assert_eq!(new.create_branch.as_deref(), Some("fresh"));
    assert_eq!(new.commitish, None);
}

#[test]
fn renames_a_worktree_next_to_itself() {
    let path = PathBuf::from(r"C:\work\before");
    assert_eq!(
        renamed_worktree_path(&path, "after"),
        PathBuf::from(r"C:\work\after")
    );
    assert!(can_rename_worktree("after", &path));
    assert!(!can_rename_worktree("before", &path));
    assert!(!can_rename_worktree("", &path));
}

struct Setup {
    test: TestRepository,
    storage: Storage,
    repository: Repository,
}

fn setup() -> Setup {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("Initial commit");
    let storage = Storage::new(Database::open_in_memory().unwrap());
    let new = NewRepository::new(test.repository.path.clone());
    let repository = storage
        .run(|database| repositories::insert(database, &new))
        .unwrap();
    Setup {
        test,
        storage,
        repository,
    }
}

fn sibling(setup: &Setup, name: &str) -> PathBuf {
    setup.test.path().parent().unwrap().join(name)
}

fn add(setup: &Setup, path: &Path, branch: &str) -> Repository {
    let options = AddWorktreeOptions {
        create_branch: Some(branch.to_owned()),
        commitish: None,
    };
    let git = &setup.test.git;
    let change = block_on(add_worktree_and_switch(
        git,
        &setup.storage,
        &setup.repository,
        path,
        &options,
    ))
    .unwrap();
    assert_eq!(change.previous_id, setup.repository.id);
    change.repository
}

#[test]
fn adding_a_worktree_switches_the_repository_to_it() {
    let setup = setup();
    let path = sibling(&setup, "linked");
    let switched = add(&setup, &path, "linked");
    assert_eq!(switched.id, setup.repository.id);
    assert_eq!(switched.path.as_path(), path);
    assert!(switched.git_dir.unwrap().ends_with("worktrees/linked"));
    assert_eq!(
        switched.main_worktree_path.as_deref(),
        Some(setup.test.path())
    );
    let stored = setup.storage.run(repositories::all).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].path.as_path(), path);
}

#[test]
fn switching_to_a_known_repository_selects_it_instead() {
    let setup = setup();
    let path = sibling(&setup, "known");
    let switched = add(&setup, &path, "known");
    let new = NewRepository::new(RepositoryPath::new(setup.test.path()).unwrap());
    let main = setup
        .storage
        .run(|database| repositories::insert(database, &new))
        .unwrap();
    let git = &setup.test.git;
    let change = block_on(switch_worktree(
        git,
        &setup.storage,
        &switched,
        setup.test.path(),
    ))
    .unwrap();
    assert_eq!(change.repository.id, main.id);
    let refused = block_on(switch_worktree(
        git,
        &setup.storage,
        &switched,
        &sibling(&setup, "nowhere"),
    ));
    assert!(matches!(refused, Err(StateError::Message(_))));
}

#[test]
fn tracks_a_worktree_whose_folder_went_missing() {
    let setup = setup();
    let path = sibling(&setup, "missing");
    add(&setup, &path, "missing");
    let git = &setup.test.git;
    let main = &setup.repository;
    assert!(!block_on(is_still_missing(git, main, &path)).unwrap());
    fs::remove_dir_all(&path).unwrap();
    assert!(block_on(is_still_missing(git, main, &path)).unwrap());
    block_on(delete_worktree_folder(
        git,
        main,
        &path,
        WorktreeRemoval::Normal,
    ))
    .unwrap();
    let left = block_on(list_worktrees(git, setup.test.path())).unwrap();
    assert_eq!(left.len(), 1);
}

#[test]
fn renaming_the_current_worktree_records_its_new_path() {
    let setup = setup();
    let path = sibling(&setup, "before");
    let current = add(&setup, &path, "before");
    let new_path = sibling(&setup, "after");
    let git = &setup.test.git;
    let moved = block_on(move_worktree_folder(
        git,
        &setup.storage,
        &current,
        &path,
        &new_path,
    ))
    .unwrap();
    assert_eq!(moved.unwrap().path.as_path(), new_path);
    let other = sibling(&setup, "other");
    let main = &setup.repository;
    let options = AddWorktreeOptions {
        create_branch: Some("other".to_owned()),
        commitish: None,
    };
    block_on(desktop_git::add_worktree(git, main, &other, &options)).unwrap();
    let renamed = sibling(&setup, "renamed");
    let moved = block_on(move_worktree_folder(
        git,
        &setup.storage,
        main,
        &other,
        &renamed,
    ))
    .unwrap();
    assert_eq!(moved, None);
    assert!(renamed.exists());
}

#[test]
fn keeps_raw_git_output_for_the_terminal() {
    let setup = setup();
    let git = &setup.test.git;
    let path = sibling(&setup, "dirty");
    add(&setup, &path, "dirty");
    fs::write(path.join("scratch.txt"), "draft\n").unwrap();
    let main = &setup.repository;
    let error = block_on(delete_worktree_folder(
        git,
        main,
        &path,
        WorktreeRemoval::Normal,
    ))
    .unwrap_err();
    let failure = WorktreeFailure::from(&error);
    assert!(matches!(failure, WorktreeFailure::Terminal(_)));
    assert!(failure.text().contains("untracked files"));
    let message = WorktreeFailure::from(&StateError::Message("plain".to_owned()));
    assert_eq!(message, WorktreeFailure::Message("plain".to_owned()));
}
