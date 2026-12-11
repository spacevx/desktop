use desktop_models::{ConflictedFileStatus, GitStatusEntry, ManualConflictResolution};

const MARKERS_PER_CONFLICT: usize = 3;
const MANUAL_CONFLICT: &str = "Manual conflict";
const DEFAULT_TARGET_BRANCH: &str = "target branch";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnmergedSide {
    Added,
    Modified,
    Deleted,
}

const fn side_of(entry: GitStatusEntry) -> UnmergedSide {
    match entry {
        GitStatusEntry::Added => UnmergedSide::Added,
        GitStatusEntry::Deleted => UnmergedSide::Deleted,
        GitStatusEntry::Modified
        | GitStatusEntry::Renamed
        | GitStatusEntry::Copied
        | GitStatusEntry::Unchanged
        | GitStatusEntry::Untracked
        | GitStatusEntry::Ignored
        | GitStatusEntry::UpdatedButUnmerged => UnmergedSide::Modified,
    }
}

fn suffix(preposition: &str, branch: Option<&str>) -> String {
    branch
        .filter(|branch| !branch.is_empty())
        .map_or_else(String::new, |branch| format!(" {preposition} {branch}"))
}

pub const fn conflict_count(conflict_marker_count: usize) -> usize {
    conflict_marker_count.div_ceil(MARKERS_PER_CONFLICT)
}

pub fn conflict_count_label(conflict_marker_count: usize) -> String {
    match conflict_count(conflict_marker_count) {
        1 => "1 conflict".to_owned(),
        count => format!("{count} conflicts"),
    }
}

pub fn conflicted_files_summary(count: usize) -> String {
    match count {
        1 => "1 conflicted file".to_owned(),
        count => format!("{count} conflicted files"),
    }
}

pub fn manual_resolution_label(entry: GitStatusEntry, branch: Option<&str>) -> String {
    match side_of(entry) {
        UnmergedSide::Added => format!("Use the added file{}", suffix("from", branch)),
        UnmergedSide::Modified => format!("Use the modified file{}", suffix("from", branch)),
        UnmergedSide::Deleted => format!("Do not include this file{}", suffix("on", branch)),
    }
}

fn resolution_description(entry: GitStatusEntry, branch: Option<&str>) -> String {
    let side = match side_of(entry) {
        UnmergedSide::Added => "added",
        UnmergedSide::Modified => "modified",
        UnmergedSide::Deleted => "deleted",
    };
    format!("Using the {side} file{}", suffix("from", branch))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedFileSummary {
    NoConflictsRemaining,
    Resolution(String),
}

impl ResolvedFileSummary {
    pub fn text(&self) -> &str {
        match self {
            Self::NoConflictsRemaining => "No conflicts remaining",
            Self::Resolution(text) => text,
        }
    }
}

pub fn resolved_file_summary(
    status: &ConflictedFileStatus,
    resolution: Option<ManualConflictResolution>,
    branch: Option<&str>,
) -> ResolvedFileSummary {
    if let ConflictedFileStatus::WithMarkers {
        conflict_marker_count: 0,
        ..
    } = status
    {
        return ResolvedFileSummary::NoConflictsRemaining;
    }
    let entry = status.entry();
    match resolution {
        Some(ManualConflictResolution::Ours) => {
            ResolvedFileSummary::Resolution(resolution_description(entry.us, branch))
        }
        Some(ManualConflictResolution::Theirs) => {
            ResolvedFileSummary::Resolution(resolution_description(entry.them, branch))
        }
        None => ResolvedFileSummary::NoConflictsRemaining,
    }
}

pub fn manual_conflict_message(
    status: &ConflictedFileStatus,
    our_branch: Option<&str>,
    their_branch: Option<&str>,
) -> String {
    let entry = status.entry();
    let is_deleted_by_us = entry.us == GitStatusEntry::Deleted;
    let is_deleted_by_them = entry.them == GitStatusEntry::Deleted;
    if !is_deleted_by_us && !is_deleted_by_them {
        return MANUAL_CONFLICT.to_owned();
    }
    let target = their_branch
        .filter(|_| is_deleted_by_them)
        .or_else(|| our_branch.filter(|_| is_deleted_by_us))
        .unwrap_or(DEFAULT_TARGET_BRANCH);
    format!("File does not exist on {target}.")
}

pub fn resolution_banner_message(
    resolved_count: usize,
    conflicted_count: usize,
    has_seen_resolved_files: bool,
) -> Option<String> {
    match (resolved_count, conflicted_count) {
        (0, _) if !has_seen_resolved_files => None,
        (0, _) => Some("All resolutions have been undone.".to_owned()),
        (_, 0) => Some("All conflicted files have been resolved.".to_owned()),
        (1, _) => Some("1 conflicted file has been resolved.".to_owned()),
        (count, _) => Some(format!("{count} conflicted files have been resolved.")),
    }
}
