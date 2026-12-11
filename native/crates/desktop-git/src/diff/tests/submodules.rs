use std::{fs, path::PathBuf};

use desktop_models::{
    AppFileStatusDetail, Diff, SubmoduleDiff, SubmoduleStatus, WorkingDirectoryFileChange,
};

use super::support::{run_git_in, status, working_directory_change, working_directory_diff};
use crate::test_support::{TestRepository, fixture_repository};

const SUBMODULE_PATH: &str = "foo/submodule";
const SUBMODULE_FIELD_PREFIX: char = 'S';

fn submodule_path(repository: &TestRepository, component: &str) -> PathBuf {
    repository
        .path()
        .join("foo")
        .join("submodule")
        .join(component)
}

fn write_in_submodule(repository: &TestRepository, name: &str, contents: &str) {
    fs::write(submodule_path(repository, name), contents).unwrap();
}

fn commit_in_submodule(repository: &TestRepository) {
    let output = run_git_in(
        &submodule_path(repository, ""),
        &["commit", "-a", "-m", "test"],
    );
    assert_eq!(output.exit_code, 0, "{}", output.stderr_text());
}

fn first_changed_file(repository: &TestRepository) -> WorkingDirectoryFileChange {
    let output = repository.git(&["status", "--porcelain=2", "-z", "--untracked-files=all"]);
    let text = output.stdout_text();
    let entry = text.split('\0').next().unwrap();
    let fields: Vec<&str> = entry.splitn(9, ' ').collect();
    assert_eq!(fields[0], "1", "{entry}");
    let flags: Vec<char> = fields[2].chars().collect();
    assert_eq!(flags[0], SUBMODULE_FIELD_PREFIX, "{entry}");
    let submodule_status = SubmoduleStatus {
        has_commit_changed: flags[1] == 'C',
        has_modified_changes: flags[2] == 'M',
        has_untracked_changes: flags[3] == 'U',
    };
    let status =
        status(AppFileStatusDetail::Modified).with_submodule_status(Some(submodule_status));
    working_directory_change(fields[8], status)
}

fn submodule_diff(repository: &TestRepository) -> SubmoduleDiff {
    let file = first_changed_file(repository);
    let Diff::Submodule(diff) = working_directory_diff(repository, &file) else {
        panic!("expected a submodule diff");
    };
    diff
}

#[test]
fn can_get_the_diff_for_a_submodule_with_the_right_paths() {
    let repository = fixture_repository("submodule-basic-setup");
    write_in_submodule(&repository, "README.md", "hello\n");

    let diff = submodule_diff(&repository);
    assert_eq!(diff.full_path, submodule_path(&repository, ""));
    assert_eq!(diff.path, SUBMODULE_PATH);
    assert_eq!(
        diff.url.as_deref(),
        Some("https://github.com/shiftkey/submodule-test-case")
    );
}

#[test]
fn can_get_the_diff_for_a_submodule_with_only_modified_changes() {
    let repository = fixture_repository("submodule-basic-setup");
    write_in_submodule(&repository, "README.md", "hello\n");

    let diff = submodule_diff(&repository);
    assert_eq!(diff.old_sha, None);
    assert_eq!(diff.new_sha, None);
    assert!(!diff.status.has_commit_changed);
    assert!(diff.status.has_modified_changes);
    assert!(!diff.status.has_untracked_changes);
}

#[test]
fn can_get_the_diff_for_a_submodule_with_only_untracked_changes() {
    let repository = fixture_repository("submodule-basic-setup");
    write_in_submodule(&repository, "NEW.md", "hello\n");

    let diff = submodule_diff(&repository);
    assert_eq!(diff.old_sha, None);
    assert_eq!(diff.new_sha, None);
    assert!(!diff.status.has_commit_changed);
    assert!(!diff.status.has_modified_changes);
    assert!(diff.status.has_untracked_changes);
}

#[test]
fn can_get_the_diff_for_a_submodule_with_a_commit_change() {
    let repository = fixture_repository("submodule-basic-setup");
    write_in_submodule(&repository, "README.md", "hello\n");
    commit_in_submodule(&repository);

    let diff = submodule_diff(&repository);
    let old_sha = diff.old_sha.unwrap();
    let new_sha = diff.new_sha.unwrap();
    assert_eq!(old_sha.as_str().len(), 40);
    assert_eq!(new_sha.as_str().len(), 40);
    assert_ne!(old_sha, new_sha);
    assert!(diff.status.has_commit_changed);
    assert!(!diff.status.has_modified_changes);
    assert!(!diff.status.has_untracked_changes);
}

#[test]
fn can_get_the_diff_for_a_submodule_with_all_kinds_of_changes() {
    let repository = fixture_repository("submodule-basic-setup");
    write_in_submodule(&repository, "README.md", "hello\n");
    commit_in_submodule(&repository);
    write_in_submodule(&repository, "README.md", "bye\n");
    write_in_submodule(&repository, "NEW.md", "new!!\n");

    let diff = submodule_diff(&repository);
    assert!(diff.old_sha.is_some());
    assert!(diff.new_sha.is_some());
    assert!(diff.status.has_commit_changed);
    assert!(diff.status.has_modified_changes);
    assert!(diff.status.has_untracked_changes);
}
