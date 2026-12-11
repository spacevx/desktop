use desktop_models::{AppFileStatus, AppFileStatusDetail, AppFileStatusKind, TextDiff};

use super::support::{
    History, expect_text, head_sha, make_commit, renamed_from, setup_history, status,
    update_remote_ref,
};
use crate::{
    ChangedFile, ChangesetData, MergeBaseDiffRequest, WhitespaceChanges,
    get_branch_merge_base_changed_files, get_branch_merge_base_diff,
    test_support::{TestRepository, block_on, git},
};

fn changed_files(repository: &TestRepository, from: &str, to: &str, tip: &str) -> ChangesetData {
    block_on(get_branch_merge_base_changed_files(
        &git(),
        &repository.repository,
        from,
        to,
        tip,
    ))
    .unwrap()
    .unwrap()
}

fn merge_base_diff(
    repository: &TestRepository,
    file: (&str, &AppFileStatus),
    request: &MergeBaseDiffRequest<'_>,
) -> TextDiff {
    let (path, status) = file;
    let diff = block_on(get_branch_merge_base_diff(
        &git(),
        &repository.repository,
        ChangedFile::new(path, status),
        request,
    ));
    expect_text(diff.unwrap())
}

fn rename_file(repository: &TestRepository) -> String {
    repository.git(&["mv", "--", "file.txt", "-file.txt"]);
    repository.git(&["commit", "-m", "rename file"]);
    let renamed = head_sha(repository);
    update_remote_ref(repository, "renamed", &renamed);
    renamed
}

fn revision_pairs<'a>(base: &'a str, tip: &'a str) -> [(&'a str, &'a str); 3] {
    [
        ("--remote/base", "--remote/main"),
        (base, "--remote/main"),
        ("--remote/base", tip),
    ]
}

#[test]
fn merge_base_changed_files_preserve_statuses_statistics_and_revisions() {
    let History {
        repository,
        base,
        tip,
        ..
    } = setup_history();
    for (from, to) in revision_pairs(&base, &tip) {
        let changes = changed_files(&repository, from, to, &tip);
        assert_eq!((changes.lines_added, changes.lines_deleted), (2, 1));
        let files: Vec<_> = changes
            .files
            .iter()
            .map(|file| {
                (
                    file.path.as_str(),
                    file.kind(),
                    file.commitish.as_str(),
                    file.parent_commitish.as_str(),
                )
            })
            .collect();
        assert_eq!(
            files,
            [
                ("file.txt", AppFileStatusKind::Modified, &*tip, &*base),
                ("other.txt", AppFileStatusKind::New, &*tip, &*base),
            ]
        );
    }

    let renamed = rename_file(&repository);
    let changes = changed_files(&repository, "--remote/main", "--remote/renamed", &renamed);
    assert_eq!((changes.lines_added, changes.lines_deleted), (0, 0));
    assert_eq!(changes.files.len(), 1);
    assert_eq!(changes.files[0].path, "-file.txt");
    assert_eq!(changes.files[0].status, renamed_from("file.txt"));
}

#[test]
fn merge_base_diff_reads_leading_dash_refs_and_limits_output_to_the_requested_file() {
    let History {
        repository,
        base,
        tip,
        ..
    } = setup_history();
    let modified = status(AppFileStatusDetail::Modified);
    for (from, to) in revision_pairs(&base, &tip) {
        let request = MergeBaseDiffRequest {
            base_branch_name: from,
            comparison_branch_name: to,
            latest_commit: &tip,
            whitespace: WhitespaceChanges::Shown,
        };
        let diff = merge_base_diff(&repository, ("file.txt", &modified), &request);
        assert_eq!(diff.text, "@@ -1 +1 @@\n-base\n+updated");
        assert!(!diff.text.contains("other.txt"));
    }

    make_commit(&repository, &[("file.txt", Some("  updated \n"))], "commit");
    let spaced = head_sha(&repository);
    update_remote_ref(&repository, "spaced", &spaced);
    let request = MergeBaseDiffRequest {
        base_branch_name: "--remote/main",
        comparison_branch_name: "--remote/spaced",
        latest_commit: &spaced,
        whitespace: WhitespaceChanges::Hidden,
    };
    let hidden = merge_base_diff(&repository, ("file.txt", &modified), &request);
    assert_eq!(hidden.hunks.len(), 0);
}

#[test]
fn merge_base_diff_preserves_old_and_leading_dash_new_paths_for_renames() {
    let History { repository, .. } = setup_history();
    let renamed = rename_file(&repository);
    let request = MergeBaseDiffRequest {
        base_branch_name: "--remote/main",
        comparison_branch_name: "--remote/renamed",
        latest_commit: &renamed,
        whitespace: WhitespaceChanges::Shown,
    };
    let diff = merge_base_diff(
        &repository,
        ("-file.txt", &renamed_from("file.txt")),
        &request,
    );
    assert_eq!(diff.text, "");
    assert_eq!(diff.hunks.len(), 0);
}
