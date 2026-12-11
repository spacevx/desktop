use super::{
    FEATURE_BRANCH, PullOutcome, REMOTE_BRANCH, ahead_behind, commit_to_local, configure,
    create_repository, fetch_origin, pull_and_compare,
};
use crate::test_support::{TestRepository, clone_repository};

fn pulled_with(fast_forward: Option<&str>) -> (PullOutcome, TestRepository) {
    let remote_repository = create_repository(FEATURE_BRANCH);
    let repository = clone_repository(&remote_repository);
    commit_to_local(&repository);
    fetch_origin(&repository);
    if let Some(fast_forward) = fast_forward {
        configure(&repository, &[("pull.ff", fast_forward)]);
    }
    (pull_and_compare(repository), remote_repository)
}

fn does_not_create_a_new_commit(fast_forward: Option<&str>) {
    let (outcome, _remote) = pulled_with(fast_forward);
    assert_eq!(outcome.new_tip, outcome.previous_tip);
}

fn is_different_from_the_tracking_branch(fast_forward: Option<&str>) {
    let (outcome, _remote) = pulled_with(fast_forward);
    assert_ne!(outcome.repository.sha_of(REMOTE_BRANCH), outcome.new_tip);
}

fn remains_ahead_of_the_tracking_branch(fast_forward: Option<&str>) {
    let (outcome, _remote) = pulled_with(fast_forward);
    assert_eq!(ahead_behind(&outcome.repository), (1, 0));
}

#[test]
fn does_not_create_a_new_commit_by_default() {
    does_not_create_a_new_commit(None);
}

#[test]
fn is_different_from_the_tracking_branch_by_default() {
    is_different_from_the_tracking_branch(None);
}

#[test]
fn remains_ahead_of_the_tracking_branch_by_default() {
    remains_ahead_of_the_tracking_branch(None);
}

#[test]
fn does_not_create_a_new_commit_without_fast_forward() {
    does_not_create_a_new_commit(Some("false"));
}

#[test]
fn is_different_from_the_tracking_branch_without_fast_forward() {
    is_different_from_the_tracking_branch(Some("false"));
}

#[test]
fn is_ahead_of_the_tracking_branch_without_fast_forward() {
    remains_ahead_of_the_tracking_branch(Some("false"));
}

#[test]
fn does_not_create_a_new_commit_with_fast_forward_only() {
    does_not_create_a_new_commit(Some("only"));
}

#[test]
fn is_different_from_the_tracking_branch_with_fast_forward_only() {
    is_different_from_the_tracking_branch(Some("only"));
}

#[test]
fn is_ahead_of_the_tracking_branch_with_fast_forward_only() {
    remains_ahead_of_the_tracking_branch(Some("only"));
}
