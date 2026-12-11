use desktop_models::{
    Branch, BranchKind, BranchName, Commit, CommitData, CommitIdentity, CommitOneLine, CommitSha,
};

use super::{
    CommitLocation, CommitRequestDecision, WorkingDirectory, amend_decision,
    checkout_commit_decision, is_checked_out, one_line, reset_decision, undo_decision,
};
use crate::Tip;

const SHA: &str = "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c";
const PARENT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER_PARENT: &str = "89abcdef0123456789abcdef0123456789abcdef";

fn commit(parents: &[&str]) -> Commit {
    let identity = CommitIdentity::parse("Mona <mona@example.com> 1475670580 +0000").unwrap();
    Commit::from(CommitData {
        sha: CommitSha::new(SHA).unwrap(),
        short_sha: "7cd6640".to_owned(),
        summary: "Fix the toolbar".to_owned(),
        body: "Details".to_owned(),
        author: identity.clone(),
        committer: identity,
        parent_shas: parents
            .iter()
            .map(|parent| CommitSha::new(parent).unwrap())
            .collect(),
        trailers: Vec::new(),
        tags: Vec::new(),
    })
}

fn branch_at(sha: &str) -> Tip {
    Tip::Valid(Branch {
        name: BranchName::new("main").unwrap(),
        upstream: None,
        tip: CommitSha::new(sha).unwrap(),
        kind: BranchKind::Local,
        reference: "refs/heads/main".to_owned(),
    })
}

#[test]
fn warns_before_undoing_over_local_changes_until_turned_off() {
    let simple = commit(&[PARENT]);
    let changed = WorkingDirectory::of_file_count(2);
    let clean = WorkingDirectory::of_file_count(0);
    assert_eq!(
        undo_decision(&simple, changed, true),
        CommitRequestDecision::Confirm
    );
    assert_eq!(
        undo_decision(&simple, changed, false),
        CommitRequestDecision::Proceed
    );
    assert_eq!(
        undo_decision(&simple, clean, true),
        CommitRequestDecision::Proceed
    );
}

#[test]
fn always_warns_before_undoing_a_merge_commit() {
    let merge = commit(&[PARENT, OTHER_PARENT]);
    let clean = WorkingDirectory::of_file_count(0);
    assert_eq!(
        undo_decision(&merge, clean, false),
        CommitRequestDecision::Confirm
    );
}

#[test]
fn warns_before_resetting_over_local_changes() {
    assert_eq!(
        reset_decision(WorkingDirectory::HasChanges),
        CommitRequestDecision::Confirm
    );
    assert_eq!(
        reset_decision(WorkingDirectory::Clean),
        CommitRequestDecision::Proceed
    );
    assert_eq!(
        checkout_commit_decision(true),
        CommitRequestDecision::Confirm
    );
    assert_eq!(
        checkout_commit_decision(false),
        CommitRequestDecision::Proceed
    );
}

#[test]
fn warns_before_amending_a_pushed_commit_on_a_branch() {
    let branch = branch_at(SHA);
    let detached = Tip::Detached {
        sha: CommitSha::new(SHA).unwrap(),
    };
    let pushed = CommitLocation::Pushed;
    assert_eq!(
        amend_decision(pushed, &branch, true),
        CommitRequestDecision::Confirm
    );
    assert_eq!(
        amend_decision(pushed, &branch, false),
        CommitRequestDecision::Proceed
    );
    assert_eq!(
        amend_decision(CommitLocation::Local, &branch, true),
        CommitRequestDecision::Proceed
    );
    assert_eq!(
        amend_decision(pushed, &detached, true),
        CommitRequestDecision::Proceed
    );
}

#[test]
fn recognizes_the_commit_already_checked_out() {
    let target = one_line(&commit(&[PARENT]));
    assert_eq!(
        target,
        CommitOneLine {
            sha: CommitSha::new(SHA).unwrap(),
            summary: "Fix the toolbar".to_owned(),
        }
    );
    assert!(is_checked_out(&branch_at(SHA), &target));
    assert!(!is_checked_out(&branch_at(PARENT), &target));
    let detached = Tip::Detached {
        sha: CommitSha::new(SHA).unwrap(),
    };
    assert!(is_checked_out(&detached, &target));
    assert!(!is_checked_out(&Tip::Unknown, &target));
}
