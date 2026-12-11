use std::fs;

use desktop_models::{AppFileStatusDetail, Diff, TextDiff};

use super::support::{expect_text, head_sha, make_commit, run_git_in, status, switch_to};
use crate::{
    ChangedFile, GitError, MergeBaseDiffRequest, WhitespaceChanges,
    get_branch_merge_base_changed_files, get_branch_merge_base_diff, get_commit_diff,
    get_commit_range_changed_files, get_commit_range_diff,
    test_support::{TestRepository, block_on, empty_repository, fixture_repository, git},
};

const IRRELEVANT_COMMIT: &str = "irrelevantToTest";
const EXTERNAL_DIFF: &str = "echo EXTERNAL_DIFF_INVOKED";

fn merge_base_diff(repository: &TestRepository, detail: AppFileStatusDetail) -> TextDiff {
    let status = status(detail);
    let request = MergeBaseDiffRequest {
        base_branch_name: "master",
        comparison_branch_name: "feature-branch",
        latest_commit: IRRELEVANT_COMMIT,
        whitespace: WhitespaceChanges::Shown,
    };
    let diff = block_on(get_branch_merge_base_diff(
        &git(),
        &repository.repository,
        ChangedFile::new("foo.md", &status),
        &request,
    ));
    expect_text(diff.unwrap())
}

fn append(repository: &TestRepository, path: &str, contents: &str) {
    let path = repository.path().join(path);
    let existing = fs::read_to_string(&path).unwrap_or_default();
    fs::write(path, format!("{existing}{contents}")).unwrap();
}

#[test]
fn loads_the_files_changed_between_two_branches_if_merged() {
    let repository = fixture_repository("submodule-basic-setup");
    repository.git(&["branch", "feature-branch"]);
    make_commit(&repository, &[("A.md", Some("A"))], "commit");
    switch_to(&repository, "feature-branch");
    make_commit(&repository, &[("feature.md", Some("feature"))], "commit");

    let changeset = block_on(get_branch_merge_base_changed_files(
        &git(),
        &repository.repository,
        "master",
        "feature-branch",
        IRRELEVANT_COMMIT,
    ))
    .unwrap()
    .unwrap();

    assert_eq!(changeset.files.len(), 1);
    assert_eq!(changeset.files[0].path, "feature.md");
    assert_eq!(changeset.files[0].commitish, IRRELEVANT_COMMIT);
}

#[test]
fn returns_none_for_unrelated_histories() {
    let repository = fixture_repository("submodule-basic-setup");
    repository.git(&["checkout", "--orphan", "orphaned-branch"]);
    repository.git(&["commit", "--allow-empty", "-m", "first commit on gh-pages"]);

    for comparison in ["feature-branch", "orphaned-branch"] {
        let changeset = block_on(get_branch_merge_base_changed_files(
            &git(),
            &repository.repository,
            "master",
            comparison,
            IRRELEVANT_COMMIT,
        ));
        assert_eq!(changeset.unwrap(), None, "{comparison}");
    }
}

#[test]
fn loads_the_diff_of_a_file_between_two_branches_if_merged() {
    let repository = fixture_repository("submodule-basic-setup");
    repository.write("foo.md", "foo\n");
    run_git_in(repository.path(), &["commit", "-a", "-m", "foo"]);
    repository.git(&["branch", "feature-branch"]);
    append(&repository, "foo.md", "bar\n");
    repository.git(&["add", "foo.md"]);
    repository.git(&["commit", "-m", "A"]);
    switch_to(&repository, "feature-branch");
    append(&repository, "foo.md", "feature\n");
    repository.git(&["add", "foo.md"]);
    repository.git(&["commit", "-m", "B"]);

    let diff = merge_base_diff(&repository, AppFileStatusDetail::New);
    assert!(!diff.text.contains("bar"));
    assert!(diff.text.contains("feature"));
}

#[test]
fn ignores_diff_external_when_computing_merge_base_diff() {
    let repository = empty_repository();
    make_commit(&repository, &[("foo.md", Some("base\n"))], "commit");
    repository.git(&["branch", "feature-branch"]);
    make_commit(&repository, &[("foo.md", Some("base\nmaster\n"))], "commit");
    switch_to(&repository, "feature-branch");
    make_commit(
        &repository,
        &[("foo.md", Some("base\nfeature\n"))],
        "commit",
    );
    repository.git(&["config", "--local", "diff.external", EXTERNAL_DIFF]);

    let diff = merge_base_diff(&repository, AppFileStatusDetail::Modified);
    assert!(diff.text.contains("+feature"));
    assert!(!diff.text.contains("EXTERNAL_DIFF_INVOKED"));
}

#[test]
fn ignores_diff_external_when_computing_commit_range_diff() {
    let repository = empty_repository();
    make_commit(&repository, &[("foo.md", Some("first\n"))], "commit");
    let first_sha = head_sha(&repository);
    make_commit(
        &repository,
        &[("foo.md", Some("first\nsecond\n"))],
        "commit",
    );
    let second_sha = head_sha(&repository);
    repository.git(&["config", "--local", "diff.external", EXTERNAL_DIFF]);

    let status = status(AppFileStatusDetail::Modified);
    let diff = block_on(get_commit_range_diff(
        &git(),
        &repository.repository,
        ChangedFile::new("foo.md", &status),
        &[first_sha, second_sha],
        WhitespaceChanges::Shown,
    ));
    let diff = expect_text(diff.unwrap());
    assert!(diff.text.contains("+second"));
    assert!(!diff.text.contains("EXTERNAL_DIFF_INVOKED"));
}

#[test]
fn falls_back_to_the_null_tree_when_the_range_starts_at_a_root_commit() {
    let repository = empty_repository();
    make_commit(&repository, &[("foo.md", Some("first\n"))], "commit");
    let first_sha = head_sha(&repository);
    make_commit(&repository, &[("bar.md", Some("second\n"))], "commit");
    let shas = [first_sha, head_sha(&repository)];

    let status = status(AppFileStatusDetail::New);
    let diff = block_on(get_commit_range_diff(
        &git(),
        &repository.repository,
        ChangedFile::new("foo.md", &status),
        &shas,
        WhitespaceChanges::Shown,
    ));
    assert_eq!(expect_text(diff.unwrap()).text, "@@ -0,0 +1 @@\n+first");

    let changeset = block_on(get_commit_range_changed_files(
        &git(),
        &repository.repository,
        &shas,
    ))
    .unwrap();
    let paths: Vec<&str> = changeset
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(paths, ["bar.md", "foo.md"]);
    assert_eq!((changeset.lines_added, changeset.lines_deleted), (2, 0));
    assert_eq!(changeset.files[0].commitish, shas[1]);
    assert_eq!(changeset.files[0].parent_commitish, crate::NULL_TREE_SHA);
}

#[test]
fn lists_the_files_changed_in_a_commit_range() {
    let repository = empty_repository();
    make_commit(&repository, &[("keep.md", Some("keep\n"))], "commit");
    make_commit(&repository, &[("foo.md", Some("first\n"))], "commit");
    let first_sha = head_sha(&repository);
    make_commit(
        &repository,
        &[("foo.md", Some("first\nsecond\n"))],
        "commit",
    );
    let shas = [first_sha, head_sha(&repository)];

    let changeset = block_on(get_commit_range_changed_files(
        &git(),
        &repository.repository,
        &shas,
    ))
    .unwrap();
    assert_eq!(changeset.files.len(), 1);
    assert_eq!(changeset.files[0].path, "foo.md");
    assert_eq!(changeset.files[0].status, status(AppFileStatusDetail::New));
    assert_eq!(changeset.files[0].parent_commitish, format!("{}^", shas[0]));
    assert_eq!((changeset.lines_added, changeset.lines_deleted), (2, 0));
}

#[test]
fn refuses_an_empty_commit_range() {
    let repository = empty_repository();
    let no_commits: [&str; 0] = [];
    let status = status(AppFileStatusDetail::Modified);
    let diff = block_on(get_commit_range_diff(
        &git(),
        &repository.repository,
        ChangedFile::new("foo.md", &status),
        &no_commits,
        WhitespaceChanges::Shown,
    ));
    assert!(matches!(diff, Err(GitError::UnexpectedOutput { .. })));
    let changeset = block_on(get_commit_range_changed_files(
        &git(),
        &repository.repository,
        &no_commits,
    ));
    assert!(matches!(changeset, Err(GitError::UnexpectedOutput { .. })));
}

#[test]
fn loads_the_diff_of_a_commit_with_and_without_whitespace_changes() {
    let repository = empty_repository();
    make_commit(&repository, &[("foo.md", Some("first\n"))], "commit");
    make_commit(&repository, &[("foo.md", Some("  first \n"))], "commit");
    let sha = head_sha(&repository);
    let status = status(AppFileStatusDetail::Modified);
    let file = ChangedFile::new("foo.md", &status);

    let shown = WhitespaceChanges::Shown;
    let diff = block_on(get_commit_diff(
        &git(),
        &repository.repository,
        file,
        &sha,
        shown,
    ));
    assert_eq!(
        expect_text(diff.unwrap()).text,
        "@@ -1 +1 @@\n-first\n+  first "
    );

    let hidden = WhitespaceChanges::Hidden;
    let diff = block_on(get_commit_diff(
        &git(),
        &repository.repository,
        file,
        &sha,
        hidden,
    ));
    assert_eq!(diff.unwrap(), Diff::Text(TextDiff::default()));
}
