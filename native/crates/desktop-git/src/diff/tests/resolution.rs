use desktop_models::TextDiff;

use super::support::{expect_text, make_commit, run_git_in, switch_to};
use crate::{
    ResolutionDiff, ResolutionStage, ResolutionTarget, WhitespaceChanges, get_resolution_diff,
    test_support::{TestRepository, block_on, empty_repository, git},
};

fn resolution_diff(
    repository: &TestRepository,
    target: ResolutionTarget<'_>,
    whitespace: WhitespaceChanges,
) -> ResolutionDiff {
    block_on(get_resolution_diff(
        &git(),
        &repository.repository,
        "file.txt",
        target,
        whitespace,
    ))
    .unwrap()
}

fn stage_diff(repository: &TestRepository, stage: ResolutionStage) -> TextDiff {
    let target = ResolutionTarget::Stage(stage);
    expect_text(resolution_diff(repository, target, WhitespaceChanges::Shown).diff)
}

fn conflicted_repository(contents: [Option<&str>; 3]) -> TestRepository {
    let [base, feature, master] = contents;
    let repository = empty_repository();
    make_commit(&repository, &[("file.txt", base)], "base");
    switch_to(&repository, "feature");
    make_commit(&repository, &[("file.txt", feature)], "feature");
    repository.git(&["checkout", "master"]);
    make_commit(&repository, &[("file.txt", master)], "master");
    let merge = run_git_in(repository.path(), &["merge", "feature", "--no-commit"]);
    assert_eq!(merge.exit_code, 1, "{}", merge.stderr_text());
    repository
}

fn text_conflict() -> TestRepository {
    conflicted_repository([
        Some("line 1\nline 2\nline 3\n"),
        Some("line 1\nfeature change\nline 3\n"),
        Some("line 1\nmaster change\nline 3\n"),
    ])
}

#[test]
fn diffs_resolved_content_against_the_on_disk_file() {
    let repository = empty_repository();
    make_commit(&repository, &[("file.txt", Some("original\n"))], "init");

    let target = ResolutionTarget::Content("modified\n");
    let result = resolution_diff(&repository, target, WhitespaceChanges::Shown);
    assert_eq!(result.old_contents, "original\n");
    assert_eq!(result.new_contents, "modified\n");
    let diff = expect_text(result.diff);
    assert!(diff.text.contains("-original"));
    assert!(diff.text.contains("+modified"));
}

#[test]
fn diffs_ours_against_the_on_disk_conflict_marker_file() {
    let repository = text_conflict();

    let diff = stage_diff(&repository, ResolutionStage::Ours);
    assert_ne!(diff.hunks.len(), 0);
    assert!(diff.text.contains("-feature change"));
}

#[test]
fn diffs_theirs_against_the_on_disk_conflict_marker_file() {
    let repository = text_conflict();

    let diff = stage_diff(&repository, ResolutionStage::Theirs);
    assert_ne!(diff.hunks.len(), 0);
    assert!(diff.text.contains("-master change"));
}

#[test]
fn shows_deletion_diff_when_file_deleted_in_requested_stage() {
    let repository =
        conflicted_repository([Some("base content\n"), None, Some("master modified\n")]);

    let target = ResolutionTarget::Stage(ResolutionStage::Theirs);
    let result = resolution_diff(&repository, target, WhitespaceChanges::Shown);
    assert_eq!(result.new_contents, "");
    assert!(expect_text(result.diff).text.contains("-master modified"));
}

#[test]
fn respects_the_hidden_whitespace_option() {
    let repository = conflicted_repository([
        Some("hello world\n"),
        Some("hello  world\nextra\n"),
        Some("hello world\nother\n"),
    ]);

    let target = ResolutionTarget::Stage(ResolutionStage::Theirs);
    let result = resolution_diff(&repository, target, WhitespaceChanges::Hidden);
    assert!(expect_text(result.diff).text.contains("extra"));
}
