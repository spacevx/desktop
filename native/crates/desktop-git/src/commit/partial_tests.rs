use std::fs;

use desktop_models::{
    AppFileStatusDetail, AppFileStatusKind, Commit, DiffSelection, InitialSelection, TextDiff,
    WorkingDirectoryFileChange,
};

use super::tests::{commit, head_history};
use crate::{
    ChangesetData, UntrackedFiles,
    diff::tests::support::{expect_text, working_directory_diff},
    get_changed_files, get_status_or_reject,
    test_support::{
        TestRepository, block_on, empty_repository, file_change, fixture_repository, git,
    },
};

const NEW_FILE: &str = "new-file.md";
const MODIFIED_FILE: &str = "modified-file.md";
const DELETED_FILE: &str = "deleted-file.md";
const GLOB_FILE: &str = "file[xo].txt";
const FILE_MATCHING_THE_GLOB: &str = "fileo.txt";
const RENAMED_FILE: &str = "renamed.txt";

fn all() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::All)
}

fn none() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::None)
}

fn tip(repository: &TestRepository) -> Commit {
    head_history(repository, 1).remove(0)
}

fn status_files(repository: &TestRepository) -> Vec<WorkingDirectoryFileChange> {
    let status = block_on(get_status_or_reject(
        &git(),
        &repository.repository,
        UntrackedFiles::All,
    ))
    .unwrap();
    status.working_directory.files().to_vec()
}

fn changed_files(repository: &TestRepository, sha: &str) -> ChangesetData {
    block_on(get_changed_files(&git(), &repository.repository, sha)).unwrap()
}

fn text_diff(repository: &TestRepository, file: &WorkingDirectoryFileChange) -> TextDiff {
    expect_text(working_directory_diff(repository, file))
}

fn modified_file_diff(repository: &TestRepository) -> TextDiff {
    let file = file_change(MODIFIED_FILE, AppFileStatusDetail::Modified).with_selection(none());
    text_diff(repository, &file)
}

fn all_but_hunk(diff: &TextDiff, hunk_index: usize) -> DiffSelection {
    let hunk = &diff.hunks[hunk_index];
    all().with_range_selection(
        hunk.unified_diff_start,
        hunk.unified_diff_end - hunk.unified_diff_start,
        false,
    )
}

fn commit_only(repository: &TestRepository, file: WorkingDirectoryFileChange) -> Commit {
    let previous_tip = tip(repository);
    let path = file.path.clone();

    let sha = commit(repository, "title", &[file]);
    assert_eq!(sha.len(), 7);

    let new_tip = tip(repository);
    assert_ne!(new_tip.sha, previous_tip.sha);
    assert_eq!(new_tip.summary, "title");
    assert_eq!(new_tip.short_sha, sha);
    let changeset = changed_files(repository, new_tip.sha.as_str());
    assert_eq!(changeset.files.len(), 1);
    assert_eq!(changeset.files[0].path, path);
    new_tip
}

fn assert_remaining_change(repository: &TestRepository, path: &str, kind: AppFileStatusKind) {
    let files = status_files(repository);
    assert_eq!(files.len(), 4);
    let file = files.iter().find(|file| file.path == path).unwrap();
    assert_eq!(file.kind(), kind);
}

#[test]
fn can_commit_some_lines_from_a_new_file() {
    let repository = fixture_repository("repo-with-changes");
    let selection = none().with_range_selection(0, 5, true);
    let file = file_change(NEW_FILE, AppFileStatusDetail::New).with_selection(selection);

    commit_only(&repository, file);

    assert_remaining_change(&repository, NEW_FILE, AppFileStatusKind::Modified);
}

#[test]
fn can_commit_the_second_hunk_from_a_modified_file() {
    let repository = fixture_repository("repo-with-changes");
    let selection = all_but_hunk(&modified_file_diff(&repository), 0);
    let file = file_change(MODIFIED_FILE, AppFileStatusDetail::Modified).with_selection(selection);

    commit_only(&repository, file);

    assert_remaining_change(&repository, MODIFIED_FILE, AppFileStatusKind::Modified);
}

#[test]
fn can_commit_a_single_delete_from_a_modified_file() {
    let repository = fixture_repository("repo-with-changes");
    let diff = modified_file_diff(&repository);
    let second_removed_line = diff.hunks[0].unified_diff_start + 5;
    let selection = none().with_range_selection(second_removed_line, 1, true);
    let file = file_change(MODIFIED_FILE, AppFileStatusDetail::Modified).with_selection(selection);

    commit_only(&repository, file);

    let committed = repository.git(&["show", "--format=", "--unified=0", "HEAD"]);
    let committed = committed.stdout_text();
    let changes: Vec<&str> = committed
        .lines()
        .skip_while(|line| !line.starts_with("@@"))
        .skip(1)
        .collect();
    assert_eq!(
        changes,
        ["-nisl eget hendrerit vestibulum. Curabitur ornare id neque ac tristique. Cras in"]
    );
}

#[test]
fn can_commit_multiple_hunks_from_a_modified_file() {
    let repository = fixture_repository("repo-with-changes");
    let selection = all_but_hunk(&modified_file_diff(&repository), 1);
    let file = file_change(MODIFIED_FILE, AppFileStatusDetail::Modified).with_selection(selection);

    commit_only(&repository, file);

    assert_remaining_change(&repository, MODIFIED_FILE, AppFileStatusKind::Modified);
}

#[test]
fn can_commit_some_lines_from_a_deleted_file() {
    let repository = fixture_repository("repo-with-changes");
    let selection = none().with_range_selection(0, 5, true);
    let file = file_change(DELETED_FILE, AppFileStatusDetail::Deleted).with_selection(selection);

    commit_only(&repository, file);

    assert_remaining_change(&repository, DELETED_FILE, AppFileStatusKind::Deleted);
}

#[test]
fn can_commit_renames_with_partially_selected_modifications() {
    let repository = empty_repository();
    repository.write("foo", "line1\n");
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.git(&["mv", "foo", "bar"]);
    repository.write("bar", "line1\nline2\nline3\n");
    let files = status_files(&repository);
    assert_eq!(files.len(), 1);
    assert!(files[0].path.contains("bar"));
    assert_eq!(files[0].kind(), AppFileStatusKind::Renamed);
    let selection = files[0]
        .selection
        .with_select_none()
        .with_line_selection(2, true);

    let sha = commit(
        &repository,
        "renamed a file",
        &[files[0].with_selection(selection)],
    );
    assert_eq!(sha.len(), 7);

    let files_after = status_files(&repository);
    assert_eq!(files_after.len(), 1);
    let diff = text_diff(&repository, &files_after[0]);
    assert_eq!(diff.hunks.len(), 1);
    assert_eq!(diff.hunks[0].lines.len(), 4);
    assert_eq!(diff.hunks[0].lines[3].text, "+line3");
}

const ORIGINAL_CONTENTS: &str = "line1\nline2\nline3\nline4\nline5\n";

fn staged_rename_with_later_edits() -> TestRepository {
    let repository = empty_repository();
    repository.write(GLOB_FILE, ORIGINAL_CONTENTS);
    repository.write(FILE_MATCHING_THE_GLOB, "unrelated content\n");
    repository.commit_all("Prepare rename");
    fs::rename(
        repository.path().join(GLOB_FILE),
        repository.path().join(RENAMED_FILE),
    )
    .unwrap();
    repository.git(&["add", "--all"]);
    let edited = format!("{ORIGINAL_CONTENTS}selected\nunselected\n");
    repository.write(RENAMED_FILE, &edited);
    repository.write(FILE_MATCHING_THE_GLOB, "unrelated edit\n");
    repository
}

fn index_of_line(diff: &TextDiff, text: &str) -> usize {
    diff.hunks
        .iter()
        .flat_map(|hunk| hunk.lines.iter().zip(hunk.unified_diff_start..))
        .find(|(line, _)| line.text == text)
        .map(|(_, index)| index)
        .unwrap()
}

#[test]
fn partially_commits_a_rename_from_a_glob_like_path_without_staging_unrelated_changes() {
    let repository = staged_rename_with_later_edits();
    let files = status_files(&repository);
    let file = files.iter().find(|file| file.path == RENAMED_FILE).unwrap();
    assert_eq!(file.kind(), AppFileStatusKind::Renamed);
    let selected_index = index_of_line(&text_diff(&repository, file), "+selected");
    let selection = file
        .selection
        .with_select_none()
        .with_line_selection(selected_index, true);

    commit(
        &repository,
        "Partial rename",
        &[file.with_selection(selection)],
    );

    let show = |object: &str| repository.git(&["show", object]).stdout_text().into_owned();
    assert_eq!(show("HEAD:fileo.txt"), "unrelated content\n");
    assert_eq!(
        show("HEAD:renamed.txt"),
        format!("{ORIGINAL_CONTENTS}selected\n")
    );
    let old = repository.git(&[
        "--literal-pathspecs",
        "ls-tree",
        "-z",
        "HEAD",
        "--",
        GLOB_FILE,
    ]);
    assert_eq!(old.stdout_text(), "");
    let read = |path: &str| fs::read_to_string(repository.path().join(path)).unwrap();
    assert_eq!(read(FILE_MATCHING_THE_GLOB), "unrelated edit\n");
    assert_eq!(
        read(RENAMED_FILE),
        format!("{ORIGINAL_CONTENTS}selected\nunselected\n")
    );
}
