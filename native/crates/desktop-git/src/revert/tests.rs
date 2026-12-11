use std::fs;

use desktop_models::Commit;

use super::revert_commit;
use crate::{
    GitError, GitErrorKind, get_commit,
    test_support::{TestRepository, block_on, empty_repository, git},
};

fn head(repository: &TestRepository) -> Commit {
    block_on(get_commit(&git(), &repository.repository, "HEAD"))
        .unwrap()
        .unwrap()
}

fn commit_count(repository: &TestRepository) -> usize {
    repository
        .git(&["rev-list", "--count", "HEAD"])
        .stdout_text()
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn reverts_a_simple_commit() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("initial content"))], "initial commit");
    repository.make_commit(&[("file.txt", Some("modified content"))], "modify file");
    let tip = head(&repository);

    block_on(revert_commit(&git(), &repository.repository, &tip, None)).unwrap();

    assert_eq!(commit_count(&repository), 3);
    assert!(head(&repository).summary.starts_with("Revert"));
    let contents = fs::read_to_string(repository.path().join("file.txt")).unwrap();
    assert_eq!(contents, "initial content");
}

#[test]
fn reverts_a_commit_that_adds_a_new_file() {
    let repository = empty_repository();
    repository.make_commit(&[("initial.txt", Some("initial"))], "initial commit");
    repository.make_commit(&[("new-file.txt", Some("new content"))], "add new file");
    let tip = head(&repository);

    block_on(revert_commit(&git(), &repository.repository, &tip, None)).unwrap();

    assert_eq!(commit_count(&repository), 3);
    assert!(!repository.path().join("new-file.txt").exists());
}

#[test]
fn reverts_a_merge_commit_against_its_first_parent() {
    let repository = empty_repository();
    repository.make_commit(&[("base.txt", Some("base"))], "base");
    repository.git(&["checkout", "-b", "topic"]);
    repository.make_commit(&[("topic.txt", Some("topic"))], "topic");
    repository.git(&["checkout", "master"]);
    repository.make_commit(&[("main.txt", Some("main"))], "main");
    repository.git(&["merge", "--no-ff", "-m", "merge topic", "topic"]);
    let merge = head(&repository);
    assert!(merge.is_merge_commit());

    block_on(revert_commit(&git(), &repository.repository, &merge, None)).unwrap();

    assert!(!repository.path().join("topic.txt").exists());
    assert!(repository.path().join("main.txt").exists());
}

#[test]
fn leaves_the_conflicts_in_place_when_the_revert_stops() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("one\n"))], "one");
    repository.make_commit(&[("file.txt", Some("two\n"))], "two");
    let reverted = head(&repository);
    repository.make_commit(&[("file.txt", Some("three\n"))], "three");

    let result = block_on(revert_commit(
        &git(),
        &repository.repository,
        &reverted,
        None,
    ));

    let Err(GitError::Command(failure)) = result else {
        panic!("the revert should stop on a conflict");
    };
    assert!(matches!(
        failure.output.error,
        Some(GitErrorKind::MergeConflicts | GitErrorKind::RevertConflicts)
    ));
    assert!(repository.path().join(".git").join("REVERT_HEAD").exists());
    assert_eq!(repository.status_entries(), ["UU file.txt"]);
}
