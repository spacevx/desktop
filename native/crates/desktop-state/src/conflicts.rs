mod commit;
mod labels;

use std::collections::BTreeMap;

use desktop_models::{
    CommitSha, ConflictedFileStatus, ManualConflictResolution, StatusResult,
    WorkingDirectoryFileChange,
};

pub use self::commit::{CommitConflicts, commit_conflicts};
pub use self::labels::{
    ResolvedFileSummary, conflict_count, conflict_count_label, conflicted_files_summary,
    manual_conflict_message, manual_resolution_label, resolution_banner_message,
    resolved_file_summary,
};

pub type ManualResolutions = BTreeMap<String, ManualConflictResolution>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictKind {
    Merge {
        current_branch: String,
        current_tip: CommitSha,
    },
    Rebase {
        current_tip: CommitSha,
        target_branch: String,
        original_branch_tip: CommitSha,
        base_branch_tip: CommitSha,
    },
    CherryPick {
        target_branch_name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictState {
    pub kind: ConflictKind,
    pub manual_resolutions: ManualResolutions,
}

fn conflict_kind(status: &StatusResult) -> Option<ConflictKind> {
    if let Some(rebase) = &status.rebase_internal_state {
        return Some(ConflictKind::Rebase {
            current_tip: status.current_tip.clone()?,
            target_branch: rebase.target_branch.clone(),
            original_branch_tip: rebase.original_branch_tip.clone(),
            base_branch_tip: rebase.base_branch_tip.clone(),
        });
    }
    if status.is_cherry_pick_head_found {
        return Some(ConflictKind::CherryPick {
            target_branch_name: status.current_branch.clone()?,
        });
    }
    let is_merging = status.is_merge_head_found || status.is_squash_message_found;
    let is_squash_without_conflicts = !status.is_merge_head_found && !status.has_conflicted_files;
    if !is_merging || is_squash_without_conflicts {
        return None;
    }
    Some(ConflictKind::Merge {
        current_branch: status.current_branch.clone()?,
        current_tip: status.current_tip.clone()?,
    })
}

impl ConflictState {
    pub fn from_status(
        status: &StatusResult,
        manual_resolutions: ManualResolutions,
    ) -> Option<Self> {
        conflict_kind(status).map(|kind| Self {
            kind,
            manual_resolutions,
        })
    }

    pub fn resolution(&self, path: &str) -> Option<ManualConflictResolution> {
        self.manual_resolutions.get(path).copied()
    }
}

pub const fn has_unresolved_conflicts(
    status: &ConflictedFileStatus,
    resolution: Option<ManualConflictResolution>,
) -> bool {
    if resolution.is_some() {
        return false;
    }
    match status {
        ConflictedFileStatus::WithMarkers {
            conflict_marker_count,
            ..
        } => *conflict_marker_count > 0,
        ConflictedFileStatus::Manual { .. } => true,
    }
}

pub fn unmerged_files(files: &[WorkingDirectoryFileChange]) -> Vec<&WorkingDirectoryFileChange> {
    files
        .iter()
        .filter(|file| file.status.conflict().is_some())
        .collect()
}

fn is_unresolved(
    file: &WorkingDirectoryFileChange,
    resolutions: &ManualResolutions,
) -> Option<bool> {
    let conflict = file.status.conflict()?;
    Some(has_unresolved_conflicts(
        conflict,
        resolutions.get(&file.path).copied(),
    ))
}

pub fn conflicted_files<'a>(
    files: &'a [WorkingDirectoryFileChange],
    resolutions: &ManualResolutions,
) -> Vec<&'a WorkingDirectoryFileChange> {
    files
        .iter()
        .filter(|file| is_unresolved(file, resolutions) == Some(true))
        .collect()
}

pub fn resolved_files<'a>(
    files: &'a [WorkingDirectoryFileChange],
    resolutions: &ManualResolutions,
) -> Vec<&'a WorkingDirectoryFileChange> {
    files
        .iter()
        .filter(|file| is_unresolved(file, resolutions) == Some(false))
        .collect()
}

pub fn has_conflicted_files(files: &[WorkingDirectoryFileChange]) -> bool {
    files.iter().any(|file| file.status.conflict().is_some())
}

#[cfg(test)]
mod tests;
