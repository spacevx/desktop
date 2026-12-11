use super::{MergeMethod, MergeResult, abort_merge, is_merge_head_set, merge};
use crate::{
    GitErrorKind,
    test_support::{TestRepository, block_on, conflicted_repository, empty_repository, git},
};

fn diverged_repository() -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("README.md", Some("base\n"))], "base");
    repository.git(&["branch", "feature"]);
    repository.make_commit(&[("main.txt", Some("main\n"))], "on master");
    repository.git(&["checkout", "feature"]);
    repository.make_commit(&[("feature.txt", Some("one\n"))], "first feature");
    repository.make_commit(&[("feature.txt", Some("two\n"))], "second feature");
    repository.git(&["checkout", "master"]);
    repository
}

fn parent_count(repository: &TestRepository) -> usize {
    let output = repository.git(&["rev-list", "--parents", "-n", "1", "HEAD"]);
    output.stdout_text().split_whitespace().count() - 1
}

#[test]
fn creates_a_merge_commit() {
    let repository = diverged_repository();
    let result = block_on(merge(
        &git(),
        &repository.repository,
        "feature",
        MergeMethod::MergeCommit,
    ));
    assert_eq!(result.unwrap(), MergeResult::Success);
    assert_eq!(parent_count(&repository), 2);
}

#[test]
fn reports_a_branch_that_is_already_merged() {
    let repository = diverged_repository();
    repository.git(&["merge", "feature"]);
    let result = block_on(merge(
        &git(),
        &repository.repository,
        "feature",
        MergeMethod::MergeCommit,
    ));
    assert_eq!(result.unwrap(), MergeResult::AlreadyUpToDate);
}

#[test]
fn squashes_the_branch_into_one_commit() {
    let repository = diverged_repository();
    let before = repository.head();
    let result = block_on(merge(
        &git(),
        &repository.repository,
        "feature",
        MergeMethod::Squash,
    ));
    assert_eq!(result.unwrap(), MergeResult::Success);
    assert_eq!(parent_count(&repository), 1);
    assert_eq!(repository.rev_parse("HEAD~1"), before);
    assert_eq!(repository.status_entries(), Vec::<String>::new());
}

#[test]
fn fails_and_leaves_the_conflicts_in_place() {
    let repository = empty_repository();
    repository.make_commit(&[("foo", Some(""))], "commit");
    repository.git(&["branch", "other-branch"]);
    repository.make_commit(&[("foo", Some("b1"))], "commit");
    repository.git(&["checkout", "other-branch"]);
    repository.make_commit(&[("foo", Some("b2"))], "commit");
    let result = block_on(merge(
        &git(),
        &repository.repository,
        "master",
        MergeMethod::MergeCommit,
    ));
    assert_eq!(result.unwrap(), MergeResult::Failed);
    assert!(block_on(is_merge_head_set(&repository.repository)));
    assert_eq!(repository.status_entries(), ["UU foo"]);
}

#[test]
fn refuses_to_overwrite_local_changes() {
    let repository = diverged_repository();
    repository.git(&["checkout", "feature"]);
    repository.make_commit(&[("README.md", Some("feature\n"))], "readme");
    repository.git(&["checkout", "master"]);
    repository.write("README.md", "local\n");
    let error = block_on(merge(
        &git(),
        &repository.repository,
        "feature",
        MergeMethod::MergeCommit,
    ))
    .unwrap_err();
    assert_eq!(error.kind(), Some(GitErrorKind::MergeWithLocalChanges));
}

#[test]
fn aborts_a_conflicted_merge() {
    let repository = conflicted_repository();
    block_on(abort_merge(&git(), &repository.repository)).unwrap();
    assert!(!block_on(is_merge_head_set(&repository.repository)));
    assert_eq!(repository.status_entries(), Vec::<String>::new());
}
