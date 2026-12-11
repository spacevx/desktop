use desktop_git::{MergeMethod, MergeTreeResult};
use desktop_models::{AheadBehind, Branch, BranchKind, BranchName, CommitSha};
use futures_lite::future::block_on;

use super::{
    AheadBehindKey, BranchComparison, CompareBranches, CompareForm, ComparisonMode,
    compare_placeholder, comparison_merge_message, load_branch_ahead_behind, load_comparison,
    load_comparison_merge_status, update_from_label,
};
use crate::{MergePreview, MessagePart, test_support::TestRepository};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn branch(name: &str, kind: BranchKind) -> Branch {
    let prefix = match kind {
        BranchKind::Local => "refs/heads",
        BranchKind::Remote => "refs/remotes",
    };
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: CommitSha::new(SHA).unwrap(),
        kind,
        reference: format!("{prefix}/{name}"),
    }
}

fn local(name: &str) -> Branch {
    branch(name, BranchKind::Local)
}

fn rendered(parts: &[MessagePart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            MessagePart::Text(text) => text.clone(),
            MessagePart::Strong(text) => format!("*{text}*"),
        })
        .collect()
}

fn comparison(mode: ComparisonMode) -> CompareForm {
    CompareForm::Branch(BranchComparison {
        branch: local("feature"),
        mode,
        ahead_behind: AheadBehind {
            ahead: 1,
            behind: 2,
        },
    })
}

#[test]
fn lists_every_branch_but_the_current_one() {
    let main = local("main");
    let all = [
        main.clone(),
        local("feature"),
        branch("origin/main", BranchKind::Remote),
        branch("github-desktop-fork/main", BranchKind::Remote),
    ];
    let branches = CompareBranches::new(Some(&main), &all, Some(&main));
    let names: Vec<&str> = branches
        .branches
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(names, ["feature", "origin/main"]);
    assert_eq!(branches.default_branch, None);
    let feature = local("feature");
    let from_feature = CompareBranches::new(Some(&feature), &all, Some(&main));
    assert_eq!(from_feature.default_branch, Some(main.clone()));
    let detached = CompareBranches::new(None, &all, Some(&main));
    assert_eq!(detached.default_branch, None);
}

#[test]
fn names_the_filter_after_the_comparison() {
    let main = local("main");
    let alone = CompareBranches::new(Some(&main), std::slice::from_ref(&main), None);
    assert_eq!(
        compare_placeholder(&alone, &CompareForm::History),
        Some("No branches to compare")
    );
    let several = CompareBranches::new(Some(&main), &[main.clone(), local("feature")], None);
    assert_eq!(
        compare_placeholder(&several, &CompareForm::History),
        Some("Select branch to compare…")
    );
    assert_eq!(
        compare_placeholder(&several, &comparison(ComparisonMode::Behind)),
        None
    );
}

#[test]
fn keeps_history_edits_to_the_history() {
    assert!(CompareForm::History.allows_history_edits());
    assert!(CompareForm::History.can_revert_commits());
    let behind = comparison(ComparisonMode::Behind);
    let ahead = comparison(ComparisonMode::Ahead);
    assert!(!behind.allows_history_edits());
    assert!(!behind.can_revert_commits());
    assert!(ahead.can_revert_commits());
    assert_eq!(
        ComparisonMode::Behind.count(AheadBehind {
            ahead: 1,
            behind: 2
        }),
        2
    );
}

#[test]
fn describes_the_merge_of_the_compared_branch() {
    let message = |status, method| {
        comparison_merge_message(status, method, "feature", "main").map(|parts| rendered(&parts))
    };
    let ready = |result, commit_count| MergePreview::Ready {
        result,
        commit_count,
    };
    assert_eq!(
        message(MergePreview::Loading, MergeMethod::Squash).as_deref(),
        Some("Checking for ability to squash automatically…")
    );
    assert_eq!(
        message(ready(MergeTreeResult::Clean, 1), MergeMethod::MergeCommit).as_deref(),
        Some("This will merge *1 commit* from *feature* into *main*")
    );
    assert_eq!(
        message(ready(MergeTreeResult::Clean, 0), MergeMethod::MergeCommit),
        None
    );
    assert_eq!(
        message(ready(MergeTreeResult::Invalid, 3), MergeMethod::MergeCommit).as_deref(),
        Some("Unable to merge unrelated histories in this repository")
    );
    let conflicts = MergeTreeResult::Conflicts {
        conflicted_files: 2,
    };
    assert_eq!(
        message(ready(conflicts, 3), MergeMethod::MergeCommit).as_deref(),
        Some("There will be *2 conflicted files* when merging *feature* into *main*")
    );
}

#[test]
fn labels_the_update_with_the_truncated_default_branch() {
    assert_eq!(update_from_label(Some("main")), "&Update from main");
    assert_eq!(update_from_label(None), "&Update from default branch");
    assert_eq!(
        update_from_label(Some(&"b".repeat(30))),
        format!("&Update from {}\u{2026}", "b".repeat(25))
    );
}

fn real_branch(test: &TestRepository, name: &str) -> Branch {
    let output = test.run(&["rev-parse", name]);
    Branch {
        tip: CommitSha::new(output.stdout_text().trim()).unwrap(),
        ..local(name)
    }
}

fn diverged() -> TestRepository {
    let test = TestRepository::empty();
    test.write("README.md", "base\n");
    test.commit_all("base");
    test.run(&["branch", "feature"]);
    test.write("main.txt", "main\n");
    test.commit_all("main only");
    test.run(&["checkout", "feature"]);
    test.write("feature.txt", "one\n");
    test.commit_all("feature one");
    test.write("feature.txt", "two\n");
    test.commit_all("feature two");
    test.run(&["checkout", "main"]);
    test
}

#[test]
fn loads_the_commits_of_each_side_of_a_comparison() {
    let test = diverged();
    let main = real_branch(&test, "main");
    let feature = real_branch(&test, "feature");
    let load = |mode| {
        block_on(load_comparison(
            &test.git,
            &test.repository,
            &main,
            &feature,
            mode,
        ))
        .unwrap()
        .unwrap()
    };
    let behind = load(ComparisonMode::Behind);
    assert_eq!(
        behind.ahead_behind,
        AheadBehind {
            ahead: 1,
            behind: 2
        }
    );
    let summaries: Vec<&str> = behind
        .commits
        .iter()
        .map(|commit| commit.summary.as_str())
        .collect();
    assert_eq!(summaries, ["feature two", "feature one"]);
    let ahead = load(ComparisonMode::Ahead);
    assert_eq!(ahead.commits.len(), 1);
    assert_eq!(ahead.commits[0].summary, "main only");
    let status = block_on(load_comparison_merge_status(
        &test.git,
        &test.repository,
        &main,
        &feature,
    ));
    assert_eq!(status, Some(MergeTreeResult::Clean));
    let key = AheadBehindKey {
        from: main.tip.clone(),
        to: feature.tip.clone(),
    };
    let counts = block_on(load_branch_ahead_behind(&test.git, &test.repository, &key));
    assert_eq!(
        counts,
        Some(AheadBehind {
            ahead: 1,
            behind: 2
        })
    );
}
