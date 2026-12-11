use desktop_models::{
    AppFileStatus, AppFileStatusDetail, CommitSha, ConflictedFileStatus, DiffSelection,
    GitStatusEntry, InitialSelection, ManualConflictResolution, RebaseInternalState, StatusResult,
    UnmergedEntry, UnmergedEntrySummary, WorkingDirectoryFileChange, WorkingDirectoryStatus,
};

use super::{
    ConflictKind, ConflictState, ManualResolutions, ResolvedFileSummary, conflict_count_label,
    conflicted_files, conflicted_files_summary, has_unresolved_conflicts, manual_conflict_message,
    manual_resolution_label, resolution_banner_message, resolved_file_summary, resolved_files,
    unmerged_files,
};

const TIP: &str = "0123456789abcdef0123456789abcdef01234567";

fn tip() -> CommitSha {
    CommitSha::new(TIP).unwrap()
}

fn status() -> StatusResult {
    StatusResult {
        current_branch: Some("main".to_owned()),
        current_upstream_branch: None,
        current_tip: Some(tip()),
        branch_ahead_behind: None,
        is_merge_head_found: false,
        is_squash_message_found: false,
        rebase_internal_state: None,
        is_cherry_pick_head_found: false,
        working_directory: WorkingDirectoryStatus::from_files(Vec::new()),
        has_conflicted_files: false,
    }
}

fn with_markers(count: usize) -> ConflictedFileStatus {
    ConflictedFileStatus::WithMarkers {
        entry: UnmergedEntry::new(UnmergedEntrySummary::BothModified, None),
        conflict_marker_count: count,
    }
}

fn manual(action: UnmergedEntrySummary) -> ConflictedFileStatus {
    ConflictedFileStatus::Manual {
        entry: UnmergedEntry::new(action, None),
    }
}

fn file(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn files() -> Vec<WorkingDirectoryFileChange> {
    vec![
        file("markers", AppFileStatusDetail::Conflicted(with_markers(3))),
        file("resolved", AppFileStatusDetail::Conflicted(with_markers(0))),
        file(
            "binary",
            AppFileStatusDetail::Conflicted(manual(UnmergedEntrySummary::BothModified)),
        ),
        file("plain", AppFileStatusDetail::Modified),
    ]
}

fn paths(files: &[&WorkingDirectoryFileChange]) -> Vec<String> {
    files.iter().map(|file| file.path.clone()).collect()
}

#[test]
fn finds_a_merge_with_conflicts() {
    let merging = StatusResult {
        is_merge_head_found: true,
        ..status()
    };
    let state = ConflictState::from_status(&merging, ManualResolutions::new()).unwrap();
    assert_eq!(
        state.kind,
        ConflictKind::Merge {
            current_branch: "main".to_owned(),
            current_tip: tip(),
        }
    );
}

#[test]
fn ignores_a_squash_message_without_conflicted_files() {
    let squashed = StatusResult {
        is_squash_message_found: true,
        ..status()
    };
    assert_eq!(
        ConflictState::from_status(&squashed, ManualResolutions::new()),
        None
    );
    let conflicted = StatusResult {
        has_conflicted_files: true,
        ..squashed
    };
    assert!(ConflictState::from_status(&conflicted, ManualResolutions::new()).is_some());
}

#[test]
fn prefers_a_rebase_then_a_cherry_pick() {
    let rebasing = StatusResult {
        is_merge_head_found: true,
        is_cherry_pick_head_found: true,
        rebase_internal_state: Some(RebaseInternalState {
            target_branch: "feature".to_owned(),
            base_branch_tip: tip(),
            original_branch_tip: tip(),
        }),
        ..status()
    };
    let state = ConflictState::from_status(&rebasing, ManualResolutions::new()).unwrap();
    assert!(matches!(state.kind, ConflictKind::Rebase { .. }));
    let cherry_picking = StatusResult {
        rebase_internal_state: None,
        ..rebasing
    };
    let state = ConflictState::from_status(&cherry_picking, ManualResolutions::new()).unwrap();
    assert_eq!(
        state.kind,
        ConflictKind::CherryPick {
            target_branch_name: "main".to_owned()
        }
    );
}

#[test]
fn has_no_conflict_without_markers_or_with_a_resolution() {
    assert!(has_unresolved_conflicts(&with_markers(3), None));
    assert!(!has_unresolved_conflicts(&with_markers(0), None));
    let binary = manual(UnmergedEntrySummary::BothModified);
    assert!(has_unresolved_conflicts(&binary, None));
    assert!(!has_unresolved_conflicts(
        &binary,
        Some(ManualConflictResolution::Ours)
    ));
}

#[test]
fn splits_resolved_and_conflicted_files() {
    let files = files();
    let mut resolutions = ManualResolutions::new();
    assert_eq!(
        paths(&unmerged_files(&files)),
        ["markers", "resolved", "binary"]
    );
    assert_eq!(
        paths(&conflicted_files(&files, &resolutions)),
        ["markers", "binary"]
    );
    resolutions.insert("binary".to_owned(), ManualConflictResolution::Theirs);
    assert_eq!(paths(&conflicted_files(&files, &resolutions)), ["markers"]);
    assert_eq!(
        paths(&resolved_files(&files, &resolutions)),
        ["resolved", "binary"]
    );
}

#[test]
fn counts_conflicts_from_markers() {
    assert_eq!(conflict_count_label(3), "1 conflict");
    assert_eq!(conflict_count_label(4), "2 conflicts");
    assert_eq!(conflict_count_label(6), "2 conflicts");
    assert_eq!(conflicted_files_summary(1), "1 conflicted file");
    assert_eq!(conflicted_files_summary(3), "3 conflicted files");
}

#[test]
fn labels_the_manual_resolutions() {
    assert_eq!(
        manual_resolution_label(GitStatusEntry::UpdatedButUnmerged, Some("main")),
        "Use the modified file from main"
    );
    assert_eq!(
        manual_resolution_label(GitStatusEntry::Added, None),
        "Use the added file"
    );
    assert_eq!(
        manual_resolution_label(GitStatusEntry::Deleted, Some("feature")),
        "Do not include this file on feature"
    );
}

#[test]
fn describes_a_resolved_file() {
    let binary = manual(UnmergedEntrySummary::DeletedByThem);
    assert_eq!(
        resolved_file_summary(&binary, Some(ManualConflictResolution::Ours), Some("main")),
        ResolvedFileSummary::Resolution("Using the modified file from main".to_owned())
    );
    assert_eq!(
        resolved_file_summary(&binary, Some(ManualConflictResolution::Theirs), None),
        ResolvedFileSummary::Resolution("Using the deleted file".to_owned())
    );
    assert_eq!(
        resolved_file_summary(&with_markers(0), None, None).text(),
        "No conflicts remaining"
    );
}

#[test]
fn names_the_branch_a_file_is_missing_from() {
    let deleted = manual(UnmergedEntrySummary::DeletedByThem);
    assert_eq!(
        manual_conflict_message(&deleted, Some("main"), Some("feature")),
        "File does not exist on feature."
    );
    assert_eq!(
        manual_conflict_message(&deleted, Some("main"), None),
        "File does not exist on target branch."
    );
    let modified = manual(UnmergedEntrySummary::BothModified);
    assert_eq!(
        manual_conflict_message(&modified, None, None),
        "Manual conflict"
    );
}

#[test]
fn reports_resolution_progress() {
    assert_eq!(resolution_banner_message(0, 2, false), None);
    assert_eq!(
        resolution_banner_message(0, 2, true).as_deref(),
        Some("All resolutions have been undone.")
    );
    assert_eq!(
        resolution_banner_message(2, 0, true).as_deref(),
        Some("All conflicted files have been resolved.")
    );
    assert_eq!(
        resolution_banner_message(1, 1, true).as_deref(),
        Some("1 conflicted file has been resolved.")
    );
    assert_eq!(
        resolution_banner_message(2, 1, true).as_deref(),
        Some("2 conflicted files have been resolved.")
    );
}
