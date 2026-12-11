use desktop_models::{Branch, BranchKind, BranchName, CommitContext, CommitSha};

use super::{AutomaticPushContext, branch_to_push_after_commit, verify_branch_to_push};
use crate::{CommitOptions, PushAfterCommit, Tip};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn valid(name: &str) -> Tip {
    Tip::Valid(Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: CommitSha::new(SHA).unwrap(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    })
}

fn pushing() -> CommitOptions {
    CommitOptions::default().with_push_after_commit(PushAfterCommit::Enabled)
}

fn decide(
    options: CommitOptions,
    commit: &CommitContext,
    tip: &Tip,
    is_allowed: bool,
) -> Option<String> {
    branch_to_push_after_commit(AutomaticPushContext {
        options,
        commit,
        tip,
        is_push_allowed: is_allowed,
    })
}

#[test]
fn pushes_the_current_branch_after_an_ordinary_commit() {
    let commit = CommitContext::default();
    assert_eq!(
        decide(pushing(), &commit, &valid("main"), true).as_deref(),
        Some("main")
    );
    let unborn = Tip::Unborn {
        reference: "main".to_owned(),
    };
    assert_eq!(
        decide(pushing(), &commit, &unborn, true).as_deref(),
        Some("main")
    );
}

#[test]
fn does_not_push_when_the_option_is_off_or_the_commit_is_special() {
    let commit = CommitContext::default();
    let amend = CommitContext {
        is_amend: true,
        ..CommitContext::default()
    };
    let main = valid("main");
    assert_eq!(decide(CommitOptions::default(), &commit, &main, true), None);
    assert_eq!(decide(pushing(), &amend, &main, true), None);
    assert_eq!(decide(pushing(), &commit, &main, false), None);
    let detached = Tip::Detached {
        sha: CommitSha::new(SHA).unwrap(),
    };
    assert_eq!(decide(pushing(), &commit, &detached, true), None);
    assert_eq!(decide(pushing(), &commit, &Tip::Unknown, true), None);
}

#[test]
fn refuses_to_push_when_the_branch_changed() {
    assert_eq!(verify_branch_to_push(&valid("main"), "main"), Ok(()));
    let changed = verify_branch_to_push(&valid("feature"), "main").unwrap_err();
    assert_eq!(
        changed,
        "Commits were saved locally, but the branch changed before automatic push. Review the current branch and use Push."
    );
    assert!(verify_branch_to_push(&Tip::Unknown, "main").is_err());
    let unborn = Tip::Unborn {
        reference: "main".to_owned(),
    };
    assert!(verify_branch_to_push(&unborn, "main").is_err());
}
