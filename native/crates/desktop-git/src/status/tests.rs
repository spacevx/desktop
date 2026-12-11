mod conflicted;
mod unconflicted;

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, AppFileStatusKind, ConflictedFileStatus, StatusResult,
    UnmergedEntry, UnmergedEntrySummary, WorkingDirectoryFileChange,
};

use super::{UntrackedFiles, get_status};
use crate::test_support::{TestRepository, block_on, git};

fn status_of(repository: &TestRepository) -> StatusResult {
    block_on(get_status(
        &git(),
        &repository.repository,
        UntrackedFiles::All,
    ))
    .unwrap()
    .expect("git status found no repository")
}

fn files_of(repository: &TestRepository) -> Vec<WorkingDirectoryFileChange> {
    status_of(repository).working_directory.files().to_vec()
}

fn conflicted_count(files: &[WorkingDirectoryFileChange]) -> usize {
    files
        .iter()
        .filter(|file| file.kind() == AppFileStatusKind::Conflicted)
        .count()
}

fn status_at<'a>(files: &'a [WorkingDirectoryFileChange], path: &str) -> &'a AppFileStatus {
    &files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("{path} is missing from the status"))
        .status
}

fn conflict_with_markers(action: UnmergedEntrySummary, count: usize) -> AppFileStatus {
    AppFileStatus::new(AppFileStatusDetail::Conflicted(
        ConflictedFileStatus::WithMarkers {
            entry: UnmergedEntry::new(action, None),
            conflict_marker_count: count,
        },
    ))
}

fn manual_conflict(action: UnmergedEntrySummary) -> AppFileStatus {
    AppFileStatus::new(AppFileStatusDetail::Conflicted(
        ConflictedFileStatus::Manual {
            entry: UnmergedEntry::new(action, None),
        },
    ))
}

fn is_manual_conflict(status: &AppFileStatus) -> bool {
    matches!(status.conflict(), Some(ConflictedFileStatus::Manual { .. }))
}
