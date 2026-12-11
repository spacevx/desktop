use desktop_models::AppFileStatusDetail;

use super::support::{expect_text, head_sha, status, working_directory_text_diff};
use crate::{
    ChangedFile, MergeBaseDiffRequest, WhitespaceChanges,
    diff::file::ensure_relative_path,
    get_branch_merge_base_diff, get_commit_diff, get_commit_range_diff,
    test_support::{TestRepository, block_on, empty_repository, git},
};

const GLOB_FILE_NAME: &str = "file[xo].txt";
const OTHER_FILE_NAME: &str = "fileo.txt";

fn commit_both_files(repository: &TestRepository, selected: &str, other: &str) -> String {
    repository.write(GLOB_FILE_NAME, selected);
    repository.write(OTHER_FILE_NAME, other);
    repository.commit_all("Change both files");
    head_sha(repository)
}

#[test]
fn marks_paths_as_literal_and_anchors_absolute_ones_at_the_top() {
    assert_eq!(ensure_relative_path("a/b.txt"), ":(literal)a/b.txt");
    assert_eq!(
        ensure_relative_path(":(glob)*.txt"),
        ":(literal):(glob)*.txt"
    );
    assert_eq!(ensure_relative_path("/a.txt"), ":(top,literal)/a.txt");
    assert_eq!(ensure_relative_path("\\a.txt"), ":(top,literal)\\a.txt");
    assert_eq!(ensure_relative_path("C:/a.txt"), ":(top,literal)C:/a.txt");
    assert_eq!(ensure_relative_path("C:\\a.txt"), ":(top,literal)C:\\a.txt");
    assert_eq!(ensure_relative_path("C:a.txt"), ":(literal)C:a.txt");
    assert_eq!(ensure_relative_path(""), ":(literal)");
}

#[test]
fn loads_only_the_selected_file_in_historical_diffs() {
    let repository = empty_repository();
    let base = commit_both_files(&repository, "base content\n", "base content\n");
    let first = commit_both_files(&repository, "selected change\n", "unrelated change\n");
    let latest = commit_both_files(&repository, "selected final\n", "unrelated final\n");
    let status = status(AppFileStatusDetail::Modified);
    let file = ChangedFile::new(GLOB_FILE_NAME, &status);
    let shown = WhitespaceChanges::Shown;
    let target = &repository.repository;

    let commit = block_on(get_commit_diff(&git(), target, file, &latest, shown));
    assert_eq!(
        expect_text(commit.unwrap()).text,
        "@@ -1 +1 @@\n-selected change\n+selected final"
    );

    let request = MergeBaseDiffRequest {
        base_branch_name: &base,
        comparison_branch_name: &latest,
        latest_commit: &latest,
        whitespace: shown,
    };
    let merge_base = block_on(get_branch_merge_base_diff(&git(), target, file, &request));
    let range = block_on(get_commit_range_diff(
        &git(),
        target,
        file,
        &[first, latest.clone()],
        shown,
    ));
    for diff in [merge_base, range] {
        assert_eq!(
            expect_text(diff.unwrap()).text,
            "@@ -1 +1 @@\n-base content\n+selected final"
        );
    }
}

#[test]
fn loads_only_the_selected_file_in_the_working_directory_diff() {
    let repository = empty_repository();
    commit_both_files(&repository, "base content\n", "base other\n");
    repository.write(GLOB_FILE_NAME, "selected change\n");
    repository.write(OTHER_FILE_NAME, "other change\n");
    repository.write("unrelated.txt", "unrelated change\n");

    let diff =
        working_directory_text_diff(&repository, GLOB_FILE_NAME, AppFileStatusDetail::Modified);
    assert_eq!(diff.text, "@@ -1 +1 @@\n-base content\n+selected change");
}
