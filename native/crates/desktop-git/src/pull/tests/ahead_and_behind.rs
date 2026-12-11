use super::{
    FEATURE_BRANCH, PullOutcome, REMOTE_BRANCH, ahead_behind, commit_to_local, commit_to_remote,
    configure, create_repository, fetch_origin, pull_and_compare, pull_origin,
};
use crate::test_support::{TestRepository, clone_repository};

fn setup() -> (TestRepository, TestRepository) {
    let remote_repository = create_repository(FEATURE_BRANCH);
    let repository = clone_repository(&remote_repository);
    commit_to_remote(&remote_repository);
    commit_to_local(&repository);
    fetch_origin(&repository);
    (repository, remote_repository)
}

fn pulled_with(config: &[(&str, &str)]) -> (PullOutcome, TestRepository) {
    let (repository, remote_repository) = setup();
    configure(&repository, config);
    (pull_and_compare(repository), remote_repository)
}

const MERGE_WITHOUT_FAST_FORWARD: [(&str, &str); 2] =
    [("pull.rebase", "false"), ("pull.ff", "false")];
const MERGE: [(&str, &str); 1] = [("pull.rebase", "false")];
const REBASE: [(&str, &str); 1] = [("pull.rebase", "true")];

#[test]
fn creates_a_merge_commit_without_rebase_and_fast_forward() {
    let (outcome, _remote) = pulled_with(&MERGE_WITHOUT_FAST_FORWARD);
    assert_ne!(outcome.new_tip, outcome.previous_tip);
    assert_eq!(outcome.repository.parents_of_tip().len(), 2);
}

#[test]
fn is_different_from_the_remote_branch_without_rebase_and_fast_forward() {
    let (outcome, _remote) = pulled_with(&MERGE_WITHOUT_FAST_FORWARD);
    assert_ne!(outcome.repository.sha_of(REMOTE_BRANCH), outcome.new_tip);
}

#[test]
fn is_ahead_of_the_tracking_branch_without_rebase_and_fast_forward() {
    let (outcome, _remote) = pulled_with(&MERGE_WITHOUT_FAST_FORWARD);
    assert_eq!(ahead_behind(&outcome.repository), (2, 0));
}

#[test]
fn creates_a_merge_commit_without_rebase() {
    let (outcome, _remote) = pulled_with(&MERGE);
    assert_ne!(outcome.new_tip, outcome.previous_tip);
    assert_eq!(outcome.repository.parents_of_tip().len(), 2);
}

#[test]
fn is_ahead_of_the_tracking_branch_without_rebase() {
    let (outcome, _remote) = pulled_with(&MERGE);
    assert_eq!(ahead_behind(&outcome.repository), (2, 0));
}

#[test]
fn does_not_create_a_merge_commit_with_rebase() {
    let (outcome, _remote) = pulled_with(&REBASE);
    assert_ne!(outcome.new_tip, outcome.previous_tip);
    assert_eq!(outcome.repository.parents_of_tip().len(), 1);
}

#[test]
fn is_ahead_of_the_tracking_branch_with_rebase() {
    let (outcome, _remote) = pulled_with(&REBASE);
    assert_eq!(ahead_behind(&outcome.repository), (1, 0));
}

#[test]
fn fails_when_the_user_blocks_merge_commits_on_pull() {
    let (repository, _remote) = setup();
    configure(
        &repository,
        &[("pull.rebase", "false"), ("pull.ff", "only")],
    );
    assert!(pull_origin(&repository).is_err());
}

#[test]
fn creates_a_merge_commit_by_default() {
    let (outcome, _remote) = pulled_with(&[]);
    assert_ne!(outcome.new_tip, outcome.previous_tip);
    assert_eq!(outcome.repository.parents_of_tip().len(), 2);
}

#[test]
fn keeps_the_configured_fast_forward_preference() {
    let (repository, _remote) = setup();
    configure(&repository, &[("pull.ff", "only")]);
    assert!(pull_origin(&repository).is_err());
}
