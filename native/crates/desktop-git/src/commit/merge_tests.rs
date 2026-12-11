use std::{collections::BTreeMap, fs};

use desktop_models::{ManualConflictResolution, UnmergedEntrySummary, WorkingDirectoryFileChange};

use super::create_merge_commit;
use crate::test_support::{
    TestRepository, block_on, conflict_with_markers, conflicted_repository,
    conflicted_repository_with_multiple_files, file_change, fixture_repository, git,
    manual_conflict,
};

const BINARY_FILE: &str = "my-cool-image.png";

fn merge_commit(
    repository: &TestRepository,
    files: &[WorkingDirectoryFileChange],
    manual_resolutions: &[(&str, ManualConflictResolution)],
) -> String {
    let manual_resolutions: BTreeMap<String, ManualConflictResolution> = manual_resolutions
        .iter()
        .map(|(path, resolution)| ((*path).to_owned(), *resolution))
        .collect();
    block_on(create_merge_commit(
        &git(),
        &repository.repository,
        files,
        &manual_resolutions,
    ))
    .unwrap()
}

fn tracked_files_of_the_multiple_file_conflict() -> Vec<WorkingDirectoryFileChange> {
    vec![
        file_change("bar", manual_conflict(UnmergedEntrySummary::DeletedByThem)),
        file_change(
            "baz",
            conflict_with_markers(UnmergedEntrySummary::BothAdded, 3),
        ),
        file_change(
            "cat",
            conflict_with_markers(UnmergedEntrySummary::BothAdded, 3),
        ),
        file_change(
            "foo",
            conflict_with_markers(UnmergedEntrySummary::BothModified, 3),
        ),
    ]
}

fn multiple_file_conflict() -> TestRepository {
    let repository = conflicted_repository_with_multiple_files();
    assert_eq!(
        repository.status_entries(),
        ["UD bar", "AA baz", "AA cat", "UU foo", "?? dog"]
    );
    repository
}

#[test]
fn creates_a_merge_commit() {
    let repository = conflicted_repository();
    assert_eq!(repository.status_entries(), ["UU foo"]);
    let files = [file_change(
        "foo",
        conflict_with_markers(UnmergedEntrySummary::BothModified, 3),
    )];

    let sha = merge_commit(&repository, &files, &[]);

    assert_eq!(sha.len(), 7);
    assert_eq!(repository.status_entries().len(), 0);
}

#[test]
fn keeps_files_chosen_to_be_added_and_commits() {
    let repository = multiple_file_conflict();
    let files = tracked_files_of_the_multiple_file_conflict();

    let sha = merge_commit(
        &repository,
        &files,
        &[("bar", ManualConflictResolution::Ours)],
    );

    assert!(repository.path().join("bar").exists());
    assert_eq!(sha.len(), 7);
    assert_eq!(repository.status_entries(), ["?? dog"]);
}

#[test]
fn deletes_files_chosen_to_be_removed_and_commits() {
    let repository = multiple_file_conflict();
    let files = tracked_files_of_the_multiple_file_conflict();

    let sha = merge_commit(
        &repository,
        &files,
        &[("bar", ManualConflictResolution::Theirs)],
    );

    assert!(!repository.path().join("bar").exists());
    assert_eq!(sha.len(), 7);
    assert_eq!(repository.status_entries(), ["?? dog"]);
}

#[test]
fn checks_out_our_content_for_a_file_added_in_both_branches() {
    let repository = multiple_file_conflict();
    let files = tracked_files_of_the_multiple_file_conflict();

    let sha = merge_commit(
        &repository,
        &files,
        &[("baz", ManualConflictResolution::Ours)],
    );

    let contents = fs::read_to_string(repository.path().join("baz")).unwrap();
    assert_eq!(contents, "b2");
    assert_eq!(sha.len(), 7);
    assert_eq!(repository.status_entries(), ["?? dog"]);
}

#[test]
fn checks_out_their_content_for_a_file_added_in_both_branches() {
    let repository = multiple_file_conflict();
    let files = tracked_files_of_the_multiple_file_conflict();

    let sha = merge_commit(
        &repository,
        &files,
        &[("baz", ManualConflictResolution::Theirs)],
    );

    let contents = fs::read_to_string(repository.path().join("baz")).unwrap();
    assert_eq!(contents, "b1");
    assert_eq!(sha.len(), 7);
    assert_eq!(repository.status_entries(), ["?? dog"]);
}

struct BinaryConflict {
    repository: TestRepository,
    file: WorkingDirectoryFileChange,
    their_contents: Vec<u8>,
    our_contents: Vec<u8>,
}

fn binary_conflict() -> BinaryConflict {
    let repository = fixture_repository("detect-conflict-in-binary-file");
    let path = repository.path().join(BINARY_FILE);
    repository.git(&["checkout", "master"]);
    let their_contents = fs::read(&path).unwrap();
    repository.git(&["checkout", "make-a-change"]);
    let our_contents = fs::read(&path).unwrap();
    repository.git_with_conflicts(&["merge", "master"]);
    assert_eq!(repository.status_entries(), [format!("UU {BINARY_FILE}")]);
    let file = file_change(
        BINARY_FILE,
        manual_conflict(UnmergedEntrySummary::BothModified),
    );
    BinaryConflict {
        repository,
        file,
        their_contents,
        our_contents,
    }
}

#[test]
fn chooses_their_version_of_a_binary_file_and_commits() {
    let conflict = binary_conflict();
    let files = [conflict.file.clone()];

    merge_commit(
        &conflict.repository,
        &files,
        &[(BINARY_FILE, ManualConflictResolution::Theirs)],
    );

    let contents = fs::read(conflict.repository.path().join(BINARY_FILE)).unwrap();
    assert_ne!(contents, conflict.our_contents);
    assert_eq!(contents, conflict.their_contents);
}

#[test]
fn chooses_our_version_of_a_binary_file_and_commits() {
    let conflict = binary_conflict();
    let files = [conflict.file.clone()];

    merge_commit(
        &conflict.repository,
        &files,
        &[(BINARY_FILE, ManualConflictResolution::Ours)],
    );

    let contents = fs::read(conflict.repository.path().join(BINARY_FILE)).unwrap();
    assert_eq!(contents, conflict.our_contents);
}

#[test]
fn fails_when_there_are_no_changes() {
    let repository = fixture_repository("test-repo");
    assert_eq!(repository.status_entries().len(), 0);

    let result = block_on(create_merge_commit(
        &git(),
        &repository.repository,
        &[],
        &BTreeMap::new(),
    ));

    let message = result.unwrap_err().to_string();
    assert!(message.contains("There are no changes to commit."));
}

#[test]
fn ignores_a_resolution_for_a_file_that_is_not_part_of_the_commit() {
    let repository = conflicted_repository();
    let files = [file_change(
        "foo",
        conflict_with_markers(UnmergedEntrySummary::BothModified, 3),
    )];

    let sha = merge_commit(
        &repository,
        &files,
        &[("missing", ManualConflictResolution::Theirs)],
    );

    assert_eq!(sha.len(), 7);
    assert_eq!(repository.status_entries().len(), 0);
}
