use super::{
    FEATURE_BRANCH, PullOutcome, REMOTE_BRANCH, ahead_behind, commit_to_remote, configure,
    create_repository, fetch_origin, pull_and_compare,
};
use crate::test_support::{TestRepository, clone_repository, make_commit};

const MERGE_WITHOUT_FAST_FORWARD: [(&str, &str); 2] =
    [("pull.rebase", "false"), ("pull.ff", "false")];
const FAST_FORWARD_ONLY: [(&str, &str); 1] = [("pull.ff", "only")];

fn pulled_with(config: &[(&str, &str)]) -> (PullOutcome, TestRepository) {
    let remote_repository = create_repository(FEATURE_BRANCH);
    let repository = clone_repository(&remote_repository);
    commit_to_remote(&remote_repository);
    make_commit(
        &remote_repository,
        &[(
            "CONTRIBUTING.md",
            "# HELLO WORLD! \nTHINGS GO HERE\nYES, THINGS",
        )],
        "Added a new file to the remote repository",
    );
    fetch_origin(&repository);
    configure(&repository, config);
    (pull_and_compare(repository), remote_repository)
}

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
fn is_now_ahead_of_the_tracking_branch_without_rebase_and_fast_forward() {
    let (outcome, _remote) = pulled_with(&MERGE_WITHOUT_FAST_FORWARD);
    assert_eq!(ahead_behind(&outcome.repository), (1, 0));
}

#[test]
fn does_not_create_a_merge_commit_with_fast_forward_only() {
    let (outcome, _remote) = pulled_with(&FAST_FORWARD_ONLY);
    assert_ne!(outcome.new_tip, outcome.previous_tip);
    assert_eq!(outcome.repository.parents_of_tip().len(), 1);
}

#[test]
fn is_the_same_as_the_remote_branch_with_fast_forward_only() {
    let (outcome, _remote) = pulled_with(&FAST_FORWARD_ONLY);
    assert_eq!(outcome.repository.sha_of(REMOTE_BRANCH), outcome.new_tip);
}

#[test]
fn is_not_behind_the_tracking_branch_with_fast_forward_only() {
    let (outcome, _remote) = pulled_with(&FAST_FORWARD_ONLY);
    assert_eq!(ahead_behind(&outcome.repository), (0, 0));
}
