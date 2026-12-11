use std::fs::OpenOptions;
use std::io::Write;

use desktop_models::AppFileStatusDetail;

use super::{
    StashEntry, branch_from_message, create_desktop_stash_entry, create_desktop_stash_message,
    drop_desktop_stash_entry, get_last_desktop_stash_entry_for_branch, get_stashed_files,
    get_stashes, move_stash_entry, parse_stashes, pop_stash_entry,
};
use crate::test_support::{
    TestRepository, block_on, empty_repository, file_change, git, git_text_in,
};

fn repository_with_readme() -> TestRepository {
    let repository = empty_repository();
    repository.write("README.md", "");
    repository.git(&["add", "README.md"]);
    repository.git(&["commit", "-m", "initial commit"]);
    repository
}

fn append(repository: &TestRepository, relative: &str, text: &str) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(repository.path().join(relative))
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

fn generate_test_stash_entry(repository: &TestRepository, branch: &str, is_desktop_entry: bool) {
    append(repository, "README.md", &uuid::Uuid::new_v4().to_string());
    let message = if is_desktop_entry {
        create_desktop_stash_message(branch)
    } else {
        "Should get filtered".to_owned()
    };
    repository.git(&["stash", "push", "-m", &message]);
}

fn stashes(repository: &TestRepository) -> Vec<StashEntry> {
    block_on(get_stashes(&git(), &repository.repository))
        .unwrap()
        .desktop_entries
}

#[test]
fn an_unborn_repository_has_no_stash_entries() {
    let repository = empty_repository();
    let result = block_on(get_stashes(&git(), &repository.repository)).unwrap();
    assert_eq!(result.desktop_entries.len(), 0);
    assert_eq!(result.stash_entry_count, 0);
}

#[test]
fn returns_an_empty_list_when_no_stash_entries_have_been_created() {
    assert_eq!(stashes(&repository_with_readme()).len(), 0);
}

#[test]
fn returns_only_the_entries_created_by_desktop() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", false);
    generate_test_stash_entry(&repository, "master", false);
    generate_test_stash_entry(&repository, "master", true);

    let result = block_on(get_stashes(&git(), &repository.repository)).unwrap();
    let entries = result.desktop_entries;
    assert_eq!(entries.len(), 1);
    let entry = entries.first().unwrap();
    assert_eq!(entry.branch_name, "master");
    assert_eq!(entry.name, "refs/stash@{0}");
    assert_eq!(entry.parents.len(), 2);
    assert_eq!(result.stash_entry_count, 2);
}

#[test]
fn parses_branch_names_from_desktop_messages() {
    assert_eq!(
        branch_from_message("On master: !!GitHub_Desktop<master>"),
        Some("master")
    );
    assert_eq!(
        branch_from_message("!!GitHub_Desktop!!GitHub_Desktop<a<b>>"),
        Some("a<b>")
    );
    assert_eq!(branch_from_message("!!GitHub_Desktop<>"), None);
    assert_eq!(branch_from_message("WIP on master"), None);
    let parsed = parse_stashes("refs/stash@{0}\0abc\0!!GitHub_Desktop<x>\0tree\0\0");
    assert_eq!(parsed.desktop_entries.first().unwrap().parents.len(), 0);
}

#[test]
fn creates_a_stash_entry_for_the_branch() {
    let repository = repository_with_readme();
    append(&repository, "README.md", "just testing stuff");

    let created = block_on(create_desktop_stash_entry(
        &git(),
        &repository.repository,
        "master",
        &[],
    ))
    .unwrap();

    assert!(created);
    let entries = stashes(&repository);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries.first().unwrap().branch_name, "master");
}

#[test]
fn reports_that_nothing_was_stashed_without_changes() {
    let repository = repository_with_readme();
    let created = block_on(create_desktop_stash_entry(
        &git(),
        &repository.repository,
        "master",
        &[],
    ))
    .unwrap();
    assert!(!created);
    assert_eq!(stashes(&repository).len(), 0);
}

#[test]
fn stashes_untracked_files_and_removes_them_from_the_working_directory() {
    let repository = repository_with_readme();
    repository.write("not-tracked.txt", "some untracked file");
    assert_eq!(repository.status_entries(), ["?? not-tracked.txt"]);
    let untracked =
        [file_change("not-tracked.txt", AppFileStatusDetail::Untracked).with_include_all(false)];

    block_on(create_desktop_stash_entry(
        &git(),
        &repository.repository,
        "master",
        &untracked,
    ))
    .unwrap();

    assert_eq!(repository.status_entries().len(), 0);
}

#[test]
fn finds_no_entry_for_a_branch_without_stashes() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "some-other-branch", true);
    let entry = block_on(get_last_desktop_stash_entry_for_branch(
        &git(),
        &repository.repository,
        "master",
    ))
    .unwrap();
    assert_eq!(entry, None);
}

#[test]
fn returns_the_last_entry_made_for_a_branch() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", true);
    generate_test_stash_entry(&repository, "master", true);
    let last = stashes(&repository).into_iter().next().unwrap();

    let entry = block_on(get_last_desktop_stash_entry_for_branch(
        &git(),
        &repository.repository,
        "master",
    ))
    .unwrap()
    .unwrap();

    assert_eq!(entry.stash_sha, last.stash_sha);
}

#[test]
fn creates_messages_in_the_desktop_format() {
    assert_eq!(
        create_desktop_stash_message("master"),
        "!!GitHub_Desktop<master>"
    );
}

#[test]
fn drops_the_entry_identified_by_its_sha() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", true);
    generate_test_stash_entry(&repository, "master", true);
    let entries = stashes(&repository);
    assert_eq!(entries.len(), 2);
    let dropped = entries.get(1).unwrap().stash_sha.clone();

    block_on(drop_desktop_stash_entry(
        &git(),
        &repository.repository,
        &dropped,
    ))
    .unwrap();

    let remaining = stashes(&repository);
    assert_eq!(remaining.len(), 1);
    assert_ne!(remaining.first().unwrap().stash_sha, dropped);
}

#[test]
fn dropping_an_unknown_entry_does_not_fail() {
    let repository = repository_with_readme();
    block_on(drop_desktop_stash_entry(
        &git(),
        &repository.repository,
        "xyz",
    ))
    .unwrap();
    generate_test_stash_entry(&repository, "master", true);
    generate_test_stash_entry(&repository, "master", true);
    generate_test_stash_entry(&repository, "master", true);
    block_on(drop_desktop_stash_entry(
        &git(),
        &repository.repository,
        "xyz",
    ))
    .unwrap();
    assert_eq!(stashes(&repository).len(), 3);
}

#[test]
fn popping_restores_the_changes_to_the_working_directory() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", true);
    let entry = stashes(&repository).into_iter().next().unwrap();
    assert_eq!(repository.status_entries().len(), 0);

    block_on(pop_stash_entry(
        &git(),
        &repository.repository,
        &entry.stash_sha,
    ))
    .unwrap();

    assert_eq!(repository.status_entries(), [" M README.md"]);
    assert_eq!(stashes(&repository).len(), 0);
}

#[test]
fn popping_with_resolvable_conflicts_restores_the_changes_and_drops_the_entry() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", true);
    let entry = stashes(&repository).into_iter().next().unwrap();
    append(&repository, "README.md", &uuid::Uuid::new_v4().to_string());
    repository.git(&["commit", "-am", "later commit"]);
    assert_eq!(repository.status_entries().len(), 0);

    block_on(pop_stash_entry(
        &git(),
        &repository.repository,
        &entry.stash_sha,
    ))
    .unwrap();

    assert_eq!(repository.status_entries().len(), 1);
    assert!(
        stashes(&repository)
            .iter()
            .all(|remaining| remaining.stash_sha != entry.stash_sha)
    );
}

#[test]
fn popping_with_unresolvable_conflicts_fails() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", true);
    let entry = stashes(&repository).into_iter().next().unwrap();
    repository.write("README.md", &uuid::Uuid::new_v4().to_string());

    let result = block_on(pop_stash_entry(
        &git(),
        &repository.repository,
        &entry.stash_sha,
    ));

    assert!(result.is_err());
}

#[test]
fn lists_the_files_of_a_stash_entry() {
    let repository = repository_with_readme();
    repository.write("added.txt", "added\n");
    repository.git(&["add", "added.txt"]);
    append(&repository, "README.md", "changed\n");
    generate_test_stash_entry(&repository, "master", true);
    let entry = stashes(&repository).into_iter().next().unwrap();

    let files = block_on(get_stashed_files(
        &git(),
        &repository.repository,
        &entry.stash_sha,
    ))
    .unwrap();

    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["README.md", "added.txt"]);
    let first = files.first().unwrap();
    assert_eq!(first.commitish, entry.stash_sha);
    assert_eq!(first.parent_commitish, format!("{}^", entry.stash_sha));
}

#[test]
fn moves_an_entry_to_another_branch() {
    let repository = repository_with_readme();
    generate_test_stash_entry(&repository, "master", true);
    let entry = stashes(&repository).into_iter().next().unwrap();

    block_on(move_stash_entry(
        &git(),
        &repository.repository,
        &entry,
        "renamed",
    ))
    .unwrap();

    let entries = stashes(&repository);
    assert_eq!(entries.len(), 1);
    let moved = entries.first().unwrap();
    assert_eq!(moved.branch_name, "renamed");
    assert_eq!(moved.tree, entry.tree);
    let message = git_text_in(
        repository.path(),
        &["log", "-g", "--format=%gs", "refs/stash"],
    );
    assert_eq!(message.trim(), "On renamed: !!GitHub_Desktop<renamed>");
}
