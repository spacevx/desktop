use std::{
    fs,
    path::{Path, PathBuf},
};

use desktop_models::{Repository, RepositoryPath, WorktreeEntry, WorktreeKind};

use super::{
    AddWorktreeOptions, WorktreeRemoval, add_worktree, list_worktrees, move_worktree,
    parse_worktree_porcelain_output, remove_worktree, resolve_main_worktree_path,
};
use crate::test_support::{TestRepository, block_on, empty_directory, empty_repository, git};

fn repository_with_commit() -> TestRepository {
    let repository = empty_repository();
    repository.write("README.md", "hello\n");
    repository.commit_all("Initial commit");
    repository
}

fn add(repository: &TestRepository, path: &Path, options: &AddWorktreeOptions) {
    block_on(add_worktree(&git(), &repository.repository, path, options)).unwrap();
}

fn new_branch(name: &str) -> AddWorktreeOptions {
    AddWorktreeOptions {
        create_branch: Some(name.to_owned()),
        commitish: None,
    }
}

fn list(repository: &TestRepository) -> Vec<WorktreeEntry> {
    block_on(list_worktrees(&git(), repository.path())).unwrap()
}

fn linked(repository: &TestRepository) -> Vec<WorktreeEntry> {
    list(repository)
        .into_iter()
        .filter(|worktree| worktree.kind == WorktreeKind::Linked)
        .collect()
}

#[test]
fn parses_every_attribute_of_the_porcelain_output() {
    let stdout = "worktree C:/work/main\0HEAD 1111111111111111111111111111111111111111\0branch refs/heads/main\0\0worktree C:/work/detached\0HEAD 2222222222222222222222222222222222222222\0detached\0locked moving disks\0\0worktree C:/work/gone\0HEAD 3333333333333333333333333333333333333333\0branch refs/heads/gone\0prunable gitdir file points to non-existent location\0\0";
    let entries = parse_worktree_porcelain_output(stdout);
    assert_eq!(entries.len(), 3);
    let main = &entries[0];
    assert_eq!(main.path, PathBuf::from(r"C:\work\main"));
    assert_eq!(main.kind, WorktreeKind::Main);
    assert_eq!(main.branch.as_deref(), Some("refs/heads/main"));
    assert!(!main.is_detached && !main.is_locked && !main.is_prunable);
    let detached = &entries[1];
    assert_eq!(detached.kind, WorktreeKind::Linked);
    assert_eq!(detached.branch, None);
    assert!(detached.is_detached && detached.is_locked && !detached.is_prunable);
    assert_eq!(detached.head, "2222222222222222222222222222222222222222");
    assert!(entries[2].is_prunable);
    assert_eq!(parse_worktree_porcelain_output("  \n").len(), 0);
}

#[test]
fn lists_only_the_main_worktree_of_a_new_repository() {
    let repository = repository_with_commit();
    let worktrees = list(&repository);
    assert_eq!(worktrees.len(), 1);
    assert_eq!(worktrees[0].path.as_path(), repository.path());
    assert_eq!(worktrees[0].branch.as_deref(), Some("refs/heads/master"));
}

#[test]
fn adds_a_worktree_on_a_new_branch() {
    let repository = repository_with_commit();
    let place = empty_directory();
    let path = place.path().join("feature-x");
    add(&repository, &path, &new_branch("feature/x"));
    let linked = linked(&repository);
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].path, path);
    assert_eq!(linked[0].branch.as_deref(), Some("refs/heads/feature/x"));
    assert_eq!(linked[0].head, repository.text(&["rev-parse", "HEAD"]));
}

#[test]
fn adds_a_worktree_on_an_existing_branch_and_a_detached_one() {
    let repository = repository_with_commit();
    repository.git(&["branch", "existing"]);
    let place = empty_directory();
    let existing = place.path().join("existing");
    let options = AddWorktreeOptions {
        create_branch: None,
        commitish: Some("existing".to_owned()),
    };
    add(&repository, &existing, &options);
    let head = repository.text(&["rev-parse", "HEAD"]);
    let detached = place.path().join("detached");
    let options = AddWorktreeOptions {
        create_branch: None,
        commitish: Some(head.clone()),
    };
    add(&repository, &detached, &options);
    let linked = linked(&repository);
    let find = |path: &PathBuf| {
        linked
            .iter()
            .find(|worktree| &worktree.path == path)
            .unwrap()
    };
    assert_eq!(
        find(&existing).branch.as_deref(),
        Some("refs/heads/existing")
    );
    assert!(find(&detached).is_detached);
    assert_eq!(find(&detached).head, head);
}

#[test]
fn removes_a_clean_worktree_and_forces_a_dirty_one() {
    let repository = repository_with_commit();
    let place = empty_directory();
    let clean = place.path().join("clean");
    let dirty = place.path().join("dirty");
    add(&repository, &clean, &new_branch("clean"));
    add(&repository, &dirty, &new_branch("dirty"));
    fs::write(dirty.join("scratch.txt"), "work in progress\n").unwrap();

    let removal = WorktreeRemoval::Normal;
    block_on(remove_worktree(&git(), repository.path(), &clean, removal)).unwrap();
    assert!(!clean.exists());
    let refused = block_on(remove_worktree(&git(), repository.path(), &dirty, removal));
    assert!(refused.is_err());
    let force = WorktreeRemoval::Force;
    block_on(remove_worktree(&git(), repository.path(), &dirty, force)).unwrap();
    assert_eq!(linked(&repository).len(), 0);
}

#[test]
fn reports_and_removes_a_worktree_whose_folder_is_gone() {
    let repository = repository_with_commit();
    let place = empty_directory();
    let gone = place.path().join("gone");
    add(&repository, &gone, &new_branch("gone"));
    fs::remove_dir_all(&gone).unwrap();
    let listed = linked(&repository);
    assert!(listed[0].is_prunable);
    let removal = WorktreeRemoval::Normal;
    block_on(remove_worktree(&git(), repository.path(), &gone, removal)).unwrap();
    assert_eq!(linked(&repository).len(), 0);
}

#[test]
fn moves_a_linked_worktree_from_inside_it() {
    let repository = repository_with_commit();
    let place = empty_directory();
    let old_path = place.path().join("before");
    let new_path = place.path().join("after");
    add(&repository, &old_path, &new_branch("renamed"));
    let worktree = Repository::unsaved(RepositoryPath::new(&old_path).unwrap());
    block_on(move_worktree(&git(), &worktree, &old_path, &new_path)).unwrap();
    let linked = linked(&repository);
    assert_eq!(linked[0].path, new_path);
    assert!(!old_path.exists());
}

#[test]
fn resolves_the_main_worktree_of_a_linked_one() {
    let repository = repository_with_commit();
    let place = empty_directory();
    let path = place.path().join("linked");
    add(&repository, &path, &new_branch("linked"));
    let git_dir = repository
        .path()
        .join(".git")
        .join("worktrees")
        .join("linked");
    let mut worktree = Repository::unsaved(RepositoryPath::new(&path).unwrap());
    worktree.git_dir = Some(git_dir);
    let main = block_on(resolve_main_worktree_path(&git(), &worktree)).unwrap();
    assert_eq!(main.as_deref(), Some(repository.path()));

    worktree.main_worktree_path = Some(path.clone());
    let main = block_on(resolve_main_worktree_path(&git(), &worktree)).unwrap();
    assert_eq!(main, None);
    let main = block_on(resolve_main_worktree_path(&git(), &repository.repository)).unwrap();
    assert_eq!(main, None);
}
