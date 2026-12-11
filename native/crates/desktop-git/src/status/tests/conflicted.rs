use desktop_models::{AppFileStatusKind, GitStatusEntry, UnmergedEntrySummary};

use super::{
    conflict_with_markers, conflicted_count, files_of, is_manual_conflict, manual_conflict,
    status_at, status_of,
};
use crate::test_support::{
    conflicted_repository_with_multiple_files, empty_repository, fixture_repository,
};

const CONFLICT_EXIT_CODE: i32 = 1;

#[test]
fn parses_conflicted_files_with_markers() {
    let repository = conflicted_repository_with_multiple_files();
    let files = files_of(&repository);
    assert_eq!(files.len(), 5);
    assert_eq!(conflicted_count(&files), 4);

    let foo = status_at(&files, "foo");
    assert_eq!(
        foo,
        &conflict_with_markers(UnmergedEntrySummary::BothModified, 3)
    );
    let entry = foo.conflict().unwrap().entry();
    assert_eq!(entry.us, GitStatusEntry::UpdatedButUnmerged);
    assert_eq!(entry.them, GitStatusEntry::UpdatedButUnmerged);

    for path in ["baz", "cat"] {
        let status = status_at(&files, path);
        assert_eq!(
            status,
            &conflict_with_markers(UnmergedEntrySummary::BothAdded, 3)
        );
        let entry = status.conflict().unwrap().entry();
        assert_eq!(entry.us, GitStatusEntry::Added);
        assert_eq!(entry.them, GitStatusEntry::Added);
    }
}

#[test]
fn parses_conflicted_files_without_markers() {
    let repository = conflicted_repository_with_multiple_files();
    let files = files_of(&repository);
    assert_eq!(files.len(), 5);
    assert_eq!(conflicted_count(&files), 4);

    let bar = status_at(&files, "bar");
    assert_eq!(bar, &manual_conflict(UnmergedEntrySummary::DeletedByThem));
    let entry = bar.conflict().unwrap().entry();
    assert_eq!(entry.us, GitStatusEntry::UpdatedButUnmerged);
    assert_eq!(entry.them, GitStatusEntry::Deleted);
}

#[test]
fn reports_the_merge_in_progress() {
    let repository = conflicted_repository_with_multiple_files();
    let status = status_of(&repository);
    assert!(status.is_merge_head_found);
    assert!(status.has_conflicted_files);
    assert!(!status.is_squash_message_found);
    assert!(!status.is_cherry_pick_head_found);
    assert_eq!(status.rebase_internal_state, None);
    assert_eq!(status.current_branch.as_deref(), Some("other-branch"));
}

#[test]
fn parses_conflicted_files_resulting_from_popping_a_stash() {
    let repository = empty_repository();
    repository.write("README.md", "");
    repository.git(&["add", "README.md"]);
    repository.git(&["commit", "-m", "initial commit"]);

    repository.write("README.md", "5f3a9c1e7b2d4a6088c1e2f3a4b5c6d7");
    repository.git(&["stash"]);

    repository.write("README.md", "0a1b2c3d4e5f60718293a4b5c6d7e8f9");
    repository.git(&["commit", "-am", "later commit"]);

    repository.git_allowing(&["stash", "pop"], &[CONFLICT_EXIT_CODE]);

    let status = status_of(&repository);
    let files = status.working_directory.files();
    assert_eq!(files.len(), 1);
    assert_eq!(conflicted_count(files), 1);
    assert!(status.has_conflicted_files);
    assert!(!status.is_merge_head_found);
}

#[test]
fn parses_resolved_files() {
    let repository = conflicted_repository_with_multiple_files();
    repository.write("foo", "b1b2");

    let files = files_of(&repository);
    assert_eq!(files.len(), 5);
    assert_eq!(conflicted_count(&files), 4);
    assert_eq!(
        status_at(&files, "foo"),
        &conflict_with_markers(UnmergedEntrySummary::BothModified, 0)
    );
}

#[test]
fn parses_a_conflicted_image_file_on_merge() {
    let repository = fixture_repository("detect-conflict-in-binary-file");
    repository.git(&["checkout", "make-a-change"]);
    repository.git_allowing(&["merge", "master"], &[CONFLICT_EXIT_CODE]);

    let files = files_of(&repository);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].kind(), AppFileStatusKind::Conflicted);
    assert!(is_manual_conflict(&files[0].status));
}

#[test]
fn parses_a_conflicted_image_file_on_merge_after_removing() {
    let repository = fixture_repository("detect-conflict-in-binary-file");
    repository.git(&["rm", "my-cool-image.png"]);
    repository.git(&["commit", "-am", "removed the image"]);
    repository.git_allowing(&["merge", "master"], &[CONFLICT_EXIT_CODE]);

    let files = files_of(&repository);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].kind(), AppFileStatusKind::Conflicted);
    assert!(is_manual_conflict(&files[0].status));
}
