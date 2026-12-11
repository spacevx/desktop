use std::fs;

use desktop_models::{
    AppFileStatusDetail, Commit, UnmergedEntrySummary, WorkingDirectoryFileChange,
};

use super::{CommitFlag, create_commit};
use crate::{
    log::{LogOptions, get_commit, get_commits},
    test_support::{
        TestRepository, block_on, conflict_with_markers, conflicted_repository, empty_repository,
        file_change, fixture_repository, git,
    },
};

pub(super) fn commit(
    repository: &TestRepository,
    message: &str,
    files: &[WorkingDirectoryFileChange],
) -> String {
    block_on(create_commit(
        &git(),
        &repository.repository,
        message,
        files,
        &[],
    ))
    .unwrap()
}

pub(super) fn head_history(repository: &TestRepository, limit: usize) -> Vec<Commit> {
    let options = LogOptions {
        revision_range: Some("HEAD"),
        limit: Some(limit),
        ..LogOptions::default()
    };
    block_on(get_commits(&git(), &repository.repository, options)).unwrap()
}

fn head_commit(repository: &TestRepository) -> Commit {
    block_on(get_commit(&git(), &repository.repository, "HEAD"))
        .unwrap()
        .unwrap()
}

#[test]
fn commits_the_given_files() {
    let repository = fixture_repository("test-repo");
    repository.write("README.md", "Hi world\n");
    assert_eq!(repository.status_entries(), [" M README.md"]);
    let files = [file_change("README.md", AppFileStatusDetail::Modified)];

    let sha = commit(&repository, "Special commit", &files);
    assert_eq!(sha.len(), 7);

    assert_eq!(repository.status_entries().len(), 0);
    let commits = head_history(&repository, 100);
    assert_eq!(commits.len(), 6);
    assert_eq!(commits[0].summary, "Special commit");
    assert_eq!(commits[0].sha.short(), sha);
}

#[test]
fn does_not_strip_commentary_by_default() {
    let repository = fixture_repository("test-repo");
    repository.write("README.md", "Hi world\n");
    let files = [file_change("README.md", AppFileStatusDetail::Modified)];
    let message = "Special commit\n\n# this is a comment";

    let sha = commit(&repository, message, &files);
    assert_eq!(sha.len(), 7);

    let commit = head_commit(&repository);
    assert_eq!(commit.summary, "Special commit");
    assert_eq!(commit.body, "# this is a comment\n");
    assert_eq!(commit.short_sha, sha);
}

#[test]
fn can_commit_for_an_empty_repository() {
    let repository = empty_repository();
    repository.write("foo", "foo\n");
    repository.write("bar", "bar\n");
    assert_eq!(repository.status_entries(), ["?? bar", "?? foo"]);
    let files = [
        file_change("bar", AppFileStatusDetail::Untracked),
        file_change("foo", AppFileStatusDetail::Untracked),
    ];

    let sha = commit(
        &repository,
        "added two files\n\nthis is a description",
        &files,
    );
    assert_eq!(sha, "(root-commit)");

    assert_eq!(repository.status_entries().len(), 0);
    let history = head_history(&repository, 2);
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].summary, "added two files");
    assert_eq!(history[0].body, "this is a description\n");
}

fn renamed(path: &str, old_path: &str) -> WorkingDirectoryFileChange {
    let detail = AppFileStatusDetail::Renamed {
        old_path: old_path.to_owned(),
        includes_modifications: false,
    };
    file_change(path, detail)
}

#[test]
fn can_commit_renames() {
    let repository = empty_repository();
    repository.write("foo", "foo\n");
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.git(&["mv", "foo", "bar"]);
    assert_eq!(repository.status_entries(), ["R  bar", "foo"]);

    let sha = commit(&repository, "renamed a file", &[renamed("bar", "foo")]);
    assert_eq!(sha.len(), 7);

    assert_eq!(repository.status_entries().len(), 0);
}

#[test]
fn can_commit_renames_with_modifications() {
    let repository = empty_repository();
    repository.write("foo", "foo\n");
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.git(&["mv", "foo", "bar"]);
    repository.write("bar", "bar\n");

    let sha = commit(&repository, "renamed a file", &[renamed("bar", "foo")]);
    assert_eq!(sha.len(), 7);

    assert_eq!(repository.status_entries().len(), 0);
    assert_eq!(repository.head().get(..7), Some(sha.as_str()));
}

#[test]
fn creates_a_merge_commit_from_a_resolved_conflict() {
    let repository = conflicted_repository();
    assert!(repository.path().join(".git").join("MERGE_HEAD").exists());
    repository.write("foo", "b1b2");
    assert_eq!(repository.status_entries(), ["UU foo"]);
    let files = [file_change(
        "foo",
        conflict_with_markers(UnmergedEntrySummary::BothModified, 0),
    )];

    let sha = commit(&repository, "Merge commit!", &files);
    assert_eq!(sha.len(), 7);

    let commits = head_history(&repository, 5);
    assert_eq!(commits[0].parent_shas.len(), 2);
    assert_eq!(commits[0].short_sha, sha);
}

#[test]
fn can_commit_when_a_staged_new_file_is_then_deleted() {
    let repository = empty_repository();
    repository.write("first", "line1\n");
    repository.write("second", "line2\n");
    repository.git(&["add", "."]);
    fs::remove_file(repository.path().join("first")).unwrap();
    assert_eq!(repository.status_entries(), ["AD first", "A  second"]);
    let files = [file_change("second", AppFileStatusDetail::New)];

    let sha = commit(&repository, "commit everything", &files);
    assert_eq!(sha, "(root-commit)");

    assert_eq!(repository.status_entries().len(), 0);
    assert_eq!(head_commit(&repository).summary, "commit everything");
}

#[test]
fn can_commit_when_a_delete_is_staged_and_the_untracked_file_exists() {
    let repository = empty_repository();
    repository.write("first", "line1\n");
    repository.git(&["add", "first"]);
    repository.git(&["commit", "-am", "commit first file"]);
    repository.git(&["rm", "--cached", "first"]);
    repository.write("first", "line2\n");
    assert_eq!(repository.status_entries(), ["D  first", "?? first"]);
    let files = [file_change("first", AppFileStatusDetail::Untracked)];

    let sha = commit(&repository, "commit again!", &files);
    assert_eq!(sha.len(), 7);

    assert_eq!(repository.status_entries().len(), 0);
    let commit = head_commit(&repository);
    assert_eq!(commit.summary, "commit again!");
    assert_eq!(commit.short_sha, sha);
}

#[test]
fn commits_a_file_that_is_deleted_in_the_index() {
    let repository = empty_repository();
    repository.write("secret", "contents\n");
    repository.write(".gitignore", "");
    repository.git(&["add", "."]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.write("secret", "Somethign secret\n");
    repository.write(".gitignore", "secret");
    repository.git(&["rm", "--cached", "secret"]);
    assert_eq!(repository.status_entries(), [" M .gitignore", "D  secret"]);
    let tip_before = repository.head();
    let files = [
        file_change(".gitignore", AppFileStatusDetail::Modified),
        file_change("secret", AppFileStatusDetail::Deleted),
    ];

    commit(&repository, "FAIL commit", &files);

    assert_ne!(repository.head(), tip_before);
    let changes = repository.git(&["show", "--name-status", "--format=", "HEAD"]);
    assert_eq!(changes.stdout_text(), "M\t.gitignore\nD\tsecret\n");
}

#[test]
fn creates_an_empty_commit_when_empty_commits_are_allowed() {
    let repository = empty_repository();
    repository.write("file.txt", "content\n");
    let files = [file_change("file.txt", AppFileStatusDetail::Untracked)];
    commit(&repository, "initial commit", &files);
    let tip_before = repository.head();

    let sha = block_on(create_commit(
        &git(),
        &repository.repository,
        "empty commit",
        &[],
        &[CommitFlag::AllowEmpty],
    ))
    .unwrap();
    assert_eq!(sha.len(), 7);

    assert_ne!(repository.head(), tip_before);
    assert_eq!(head_commit(&repository).summary, "empty commit");
}

#[test]
fn fails_to_create_an_empty_commit_when_empty_commits_are_not_allowed() {
    let repository = empty_repository();
    repository.write("file.txt", "content\n");
    let files = [file_change("file.txt", AppFileStatusDetail::Untracked)];
    commit(&repository, "initial commit", &files);

    let result = block_on(create_commit(
        &git(),
        &repository.repository,
        "should fail",
        &[],
        &[],
    ));
    assert!(result.is_err());
}

#[test]
fn passes_the_requested_flags_to_git() {
    let repository = empty_repository();
    repository.write("file.txt", "content\n");
    let files = [file_change("file.txt", AppFileStatusDetail::Untracked)];
    commit(&repository, "initial commit", &files);
    let tip_before = repository.head();

    let sha = block_on(create_commit(
        &git(),
        &repository.repository,
        "amended commit",
        &[],
        &[CommitFlag::SignOff, CommitFlag::NoVerify, CommitFlag::Amend],
    ))
    .unwrap();
    assert_eq!(sha.len(), 7);

    assert_ne!(repository.head(), tip_before);
    assert_eq!(head_history(&repository, 5).len(), 1);
    let commit = head_commit(&repository);
    assert_eq!(commit.summary, "amended commit");
    assert_eq!(commit.trailers.len(), 1);
    assert_eq!(commit.trailers[0].token, "Signed-off-by");
}
