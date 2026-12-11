use desktop_models::{AheadBehind, Branch, BranchKind, BranchName, CommitOneLine, CommitSha};

use super::{
    do_merge_commits_exist_after_commit, get_ahead_behind, get_branch_ahead_behind,
    get_commits_between_commits, get_commits_in_range, rev_range, rev_range_inclusive,
    rev_symmetric_difference,
};
use crate::{
    diff::tests::support::{History, run_git, setup_history, update_remote_ref},
    test_support::{TestRepository, block_on, git},
};

fn merges_exist_after(repository: &TestRepository, commit_ref: Option<&str>) -> bool {
    block_on(do_merge_commits_exist_after_commit(
        &git(),
        &repository.repository,
        commit_ref,
    ))
    .unwrap()
}

fn commits_in_range(repository: &TestRepository, range: &str) -> Option<Vec<CommitOneLine>> {
    block_on(get_commits_in_range(&git(), &repository.repository, range)).unwrap()
}

fn ahead_behind(repository: &TestRepository, range: &str) -> Option<AheadBehind> {
    block_on(get_ahead_behind(&git(), &repository.repository, range)).unwrap()
}

fn one_line(sha: &str, summary: &str) -> CommitOneLine {
    CommitOneLine {
        sha: CommitSha::new(sha).unwrap(),
        summary: summary.to_owned(),
    }
}

fn diverged_history() -> History {
    let history = setup_history();
    history
        .repository
        .git(&["checkout", "-b", "other", &history.base]);
    history
        .repository
        .make_commit(&[("side.txt", Some("side\n"))], "side");
    history
}

fn branch(name: &str, upstream: Option<&str>, kind: BranchKind, tip: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: upstream.map(|upstream| BranchName::new(upstream).unwrap()),
        tip: CommitSha::new(tip).unwrap(),
        kind,
        reference: format!("refs/heads/{name}"),
    }
}

#[test]
fn formats_revision_ranges() {
    assert_eq!(rev_range("a", "b"), "a..b");
    assert_eq!(rev_range_inclusive("a", "b"), "a^..b");
    assert_eq!(rev_symmetric_difference("a", "b"), "a...b");
}

#[test]
fn detects_merges_after_leading_dash_refs() {
    let History {
        repository,
        base,
        tip,
    } = setup_history();
    assert!(!merges_exist_after(&repository, Some("--remote/base")));

    repository.git(&["checkout", "-b", "side", &base]);
    repository.make_commit(&[("side.txt", Some("side\n"))], "side");
    repository.git(&["checkout", "--detach", &tip]);
    repository.git(&["merge", "--no-ff", "-m", "merge side", "side"]);

    assert!(merges_exist_after(&repository, Some("--remote/base")));
    assert!(merges_exist_after(&repository, None));

    update_remote_ref(&repository, "merged", "HEAD");
    assert!(!merges_exist_after(&repository, Some("--remote/merged")));
}

#[test]
fn reports_no_merge_for_a_revision_that_does_not_exist() {
    let History { repository, .. } = setup_history();
    assert!(!merges_exist_after(&repository, Some("--remote/missing")));
}

#[test]
fn preserves_order_and_summaries_for_leading_dash_ranges() {
    let History {
        repository, tip, ..
    } = setup_history();
    let first = run_git(&repository, &["rev-parse", "HEAD~1"]);

    assert_eq!(
        commits_in_range(&repository, "--remote/base..--remote/main"),
        Some(vec![
            one_line(&first, "matching first"),
            one_line(&tip, "matching second"),
        ])
    );
    assert_eq!(
        commits_in_range(&repository, "--remote/main..HEAD"),
        Some(Vec::new())
    );
    assert_eq!(
        commits_in_range(&repository, "--remote/missing..HEAD"),
        None
    );
}

#[test]
fn lists_the_commits_between_two_commits() {
    let History {
        repository,
        base,
        tip,
    } = setup_history();
    let base = CommitSha::new(&base).unwrap();
    let target = CommitSha::new(&tip).unwrap();

    let commits = block_on(get_commits_between_commits(
        &git(),
        &repository.repository,
        &base,
        &target,
    ))
    .unwrap()
    .unwrap();

    let summaries: Vec<_> = commits
        .iter()
        .map(|commit| commit.summary.as_str())
        .collect();
    assert_eq!(summaries, ["matching first", "matching second"]);
}

#[test]
fn counts_both_sides_of_leading_dash_ranges() {
    let History { repository, .. } = diverged_history();

    assert_eq!(
        ahead_behind(&repository, "--remote/main...HEAD"),
        Some(AheadBehind {
            ahead: 2,
            behind: 1
        })
    );
    assert_eq!(ahead_behind(&repository, "--remote/missing...HEAD"), None);
}

#[test]
fn compares_a_local_branch_with_its_upstream() {
    let History {
        repository, tip, ..
    } = diverged_history();
    let tracked = branch("other", Some("--remote/main"), BranchKind::Local, &tip);
    let untracked = branch("other", None, BranchKind::Local, &tip);
    let remote = branch("--remote/main", Some("other"), BranchKind::Remote, &tip);
    let compare = |branch: &Branch| {
        block_on(get_branch_ahead_behind(
            &git(),
            &repository.repository,
            branch,
        ))
        .unwrap()
    };

    assert_eq!(
        compare(&tracked),
        Some(AheadBehind {
            ahead: 1,
            behind: 2
        })
    );
    assert_eq!(compare(&untracked), None);
    assert_eq!(compare(&remote), None);
}
