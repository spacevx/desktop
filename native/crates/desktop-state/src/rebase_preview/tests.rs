use desktop_models::{Branch, BranchKind, BranchName, CommitOneLine, CommitSha};
use futures_lite::future::block_on;

use super::{
    RebasePreview, can_start_rebase, load_rebase_preview, rebase_button_tooltip,
    rebase_dialog_title,
};
use crate::{MessagePart, PreviewStatus, test_support::TestRepository};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn branch(name: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: CommitSha::new(SHA).unwrap(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    }
}

fn commits(count: usize) -> Vec<CommitOneLine> {
    (0..count)
        .map(|index| CommitOneLine {
            sha: CommitSha::new(SHA).unwrap(),
            summary: format!("Commit {index}"),
        })
        .collect()
}

fn clean(ahead: usize, behind: usize) -> RebasePreview {
    RebasePreview::Clean {
        commits_ahead: commits(ahead),
        commits_behind: commits(behind),
    }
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

#[test]
fn describes_each_preview() {
    assert_eq!(
        rendered(&RebasePreview::Loading.message("main", "feature")),
        "Checking for ability to rebase automatically\u{2026}"
    );
    assert_eq!(
        rendered(&RebasePreview::Invalid.message("main", "feature")),
        "Unable to start rebase. Check you have chosen a valid branch."
    );
    assert_eq!(
        rendered(&clean(0, 3).message("main", "feature")),
        "This will fast-forward *feature* by *3 commits* to match *main*"
    );
    assert_eq!(
        rendered(&clean(1, 2).message("main", "feature")),
        "This will update *feature* by applying its *1 commit* on top of *main*"
    );
    assert_eq!(
        rendered(&clean(2, 0).message("main", "feature")),
        "*feature* is already up to date with *main*"
    );
    assert_eq!(clean(2, 0).status(), PreviewStatus::Clean);
    assert_eq!(RebasePreview::Invalid.status(), PreviewStatus::Invalid);
}

#[test]
fn starts_only_when_the_current_branch_is_behind() {
    let main = branch("main");
    let feature = branch("feature");
    assert!(can_start_rebase(Some(&main), &feature, Some(&clean(1, 2))));
    assert!(!can_start_rebase(None, &feature, Some(&clean(1, 2))));
    assert!(!can_start_rebase(
        Some(&feature),
        &feature,
        Some(&clean(1, 2))
    ));
    assert!(!can_start_rebase(Some(&main), &feature, Some(&clean(2, 0))));
    assert!(!can_start_rebase(
        Some(&main),
        &feature,
        Some(&RebasePreview::Loading)
    ));
    assert!(!can_start_rebase(
        Some(&main),
        &feature,
        Some(&RebasePreview::Invalid)
    ));
}

#[test]
fn explains_why_the_rebase_cannot_start() {
    let main = branch("main");
    let feature = branch("feature");
    assert_eq!(
        rebase_button_tooltip(Some(&feature), &feature, Some(&clean(0, 1))),
        Some("You are not able to rebase this branch onto itself.")
    );
    assert_eq!(
        rebase_button_tooltip(Some(&main), &feature, Some(&clean(1, 0))),
        Some("The current branch is already up to date with the selected branch.")
    );
    assert_eq!(
        rebase_button_tooltip(Some(&main), &feature, Some(&RebasePreview::Loading)),
        Some("The current branch is already up to date with the selected branch.")
    );
    assert_eq!(
        rebase_button_tooltip(Some(&main), &feature, Some(&clean(1, 1))),
        None
    );
}

#[test]
fn truncates_long_branch_names_in_the_title() {
    let long = "a".repeat(45);
    let title = rendered(&rebase_dialog_title(&long));
    assert_eq!(title, format!("Rebase *{}\u{2026}*", "a".repeat(40)));
}

fn real_branch(test: &TestRepository, name: &str) -> Branch {
    let output = test.run(&["rev-parse", name]);
    Branch {
        tip: CommitSha::new(output.stdout_text().trim()).unwrap(),
        ..branch(name)
    }
}

#[test]
fn counts_the_commits_on_each_side() {
    let test = TestRepository::empty();
    test.write("README.md", "base\n");
    test.commit_all("base");
    test.run(&["checkout", "-b", "feature"]);
    test.write("feature.md", "feature\n");
    test.commit_all("Feature work");
    test.run(&["checkout", "main"]);
    test.write("main.md", "one\n");
    test.commit_all("Main one");
    test.write("main.md", "two\n");
    test.commit_all("Main two");
    let main = real_branch(&test, "main");
    let feature = real_branch(&test, "feature");
    let preview = block_on(load_rebase_preview(
        &test.git,
        &test.repository,
        &main,
        &feature,
    ));
    let RebasePreview::Clean {
        commits_ahead,
        commits_behind,
    } = preview
    else {
        panic!("expected a clean preview");
    };
    assert_eq!(commits_ahead.len(), 1);
    assert_eq!(commits_behind.len(), 2);
    assert_eq!(commits_behind[0].summary, "Main one");
}
