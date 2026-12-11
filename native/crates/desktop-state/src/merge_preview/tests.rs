use desktop_git::{MergeMethod, MergeTreeResult};
use desktop_models::{Branch, BranchKind, BranchName, CommitSha};

use super::{
    MergePreview, MessagePart, PreviewStatus, can_start_merge, choose_branch_title,
    load_merge_preview,
};
use crate::test_support::TestRepository;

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

fn ready(result: MergeTreeResult, commit_count: u32) -> MergePreview {
    MergePreview::Ready {
        result,
        commit_count,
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
fn decides_when_a_merge_can_start() {
    let main = branch("main");
    let feature = branch("feature");
    let clean = Some(ready(MergeTreeResult::Clean, 2));
    assert!(can_start_merge(Some(&feature), &main, clean));
    assert!(!can_start_merge(None, &main, clean));
    assert!(!can_start_merge(Some(&main), &main, clean));
    assert!(!can_start_merge(
        Some(&feature),
        &main,
        Some(MergePreview::Loading)
    ));
    assert!(!can_start_merge(
        Some(&feature),
        &main,
        Some(ready(MergeTreeResult::Clean, 0))
    ));
    assert!(!can_start_merge(
        Some(&feature),
        &main,
        Some(ready(MergeTreeResult::Invalid, 3))
    ));
    let conflicts = MergeTreeResult::Conflicts {
        conflicted_files: 1,
    };
    assert!(can_start_merge(
        Some(&feature),
        &main,
        Some(ready(conflicts, 0))
    ));
}

#[test]
fn describes_each_preview() {
    assert_eq!(
        rendered(&MergePreview::Loading.message("feature", "main")),
        "Checking for ability to merge automatically..."
    );
    assert_eq!(
        rendered(&ready(MergeTreeResult::Clean, 0).message("feature", "main")),
        "*main* is already up to date with *feature*"
    );
    assert_eq!(
        rendered(&ready(MergeTreeResult::Clean, 1).message("feature", "main")),
        "This will merge *1 commit* from *feature* into *main*"
    );
    assert_eq!(
        rendered(&ready(MergeTreeResult::Clean, 1200).message("feature", "main")),
        "This will merge *1,200 commits* from *feature* into *main*"
    );
    assert_eq!(
        rendered(&ready(MergeTreeResult::Invalid, 0).message("feature", "main")),
        "Unable to merge unrelated histories in this repository"
    );
    let conflicts = ready(
        MergeTreeResult::Conflicts {
            conflicted_files: 2,
        },
        4,
    );
    assert_eq!(
        rendered(&conflicts.message("feature", "main")),
        "There will be *2 conflicted files* when merging *feature* into *main*"
    );
    assert_eq!(conflicts.status(), PreviewStatus::Conflicts);
}

fn real_branch(test: &TestRepository, name: &str) -> Branch {
    let output = test.run(&["rev-parse", name]);
    Branch {
        tip: CommitSha::new(output.stdout_text().trim()).unwrap(),
        ..branch(name)
    }
}

#[test]
fn loads_the_preview_of_a_real_merge() {
    let test = TestRepository::empty();
    test.write("README.md", "base\n");
    test.commit_all("base");
    test.run(&["branch", "feature"]);
    test.run(&["checkout", "feature"]);
    test.write("feature.txt", "one\n");
    test.commit_all("one");
    test.write("feature.txt", "two\n");
    test.commit_all("two");
    test.run(&["checkout", "main"]);
    let main = real_branch(&test, "main");
    let feature = real_branch(&test, "feature");
    let preview = futures_lite::future::block_on(load_merge_preview(
        &test.git,
        &test.repository,
        &main,
        &feature,
    ));
    assert_eq!(preview, ready(MergeTreeResult::Clean, 2));
}

#[test]
fn titles_the_dialog_with_the_truncated_current_branch() {
    assert_eq!(
        rendered(&choose_branch_title(MergeMethod::MergeCommit, "main")),
        "Merge into *main*"
    );
    assert_eq!(
        rendered(&choose_branch_title(MergeMethod::Squash, &"b".repeat(45))),
        format!("Squash and Merge into *{}\u{2026}*", "b".repeat(40))
    );
}
