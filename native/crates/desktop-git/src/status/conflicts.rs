use std::collections::{HashMap, HashSet};

use desktop_models::{ConflictedFileStatus, Repository, UnmergedEntry, UnmergedEntrySummary};

use crate::{
    Git, GitError, binary_paths::get_binary_paths, diff_check::get_files_with_conflict_markers,
    status_parser::StatusEntry,
};

const MERGE_HEAD: &str = "MERGE_HEAD";
const REBASE_HEAD: &str = "REBASE_HEAD";
const HEAD: &str = "HEAD";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictSource {
    Merge,
    Rebase,
    WorkingDirectory,
}

impl ConflictSource {
    const fn reference(self) -> &'static str {
        match self {
            Self::Merge => MERGE_HEAD,
            Self::Rebase => REBASE_HEAD,
            Self::WorkingDirectory => HEAD,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConflictDetails {
    conflict_counts_by_path: HashMap<String, usize>,
    binary_file_paths: HashSet<String>,
}

impl ConflictDetails {
    pub(crate) fn conflicted_state(
        &self,
        entry: UnmergedEntry,
        path: &str,
    ) -> ConflictedFileStatus {
        match entry.action {
            UnmergedEntrySummary::BothAdded | UnmergedEntrySummary::BothModified => {
                if self.binary_file_paths.contains(path) {
                    ConflictedFileStatus::Manual { entry }
                } else {
                    ConflictedFileStatus::WithMarkers {
                        entry,
                        conflict_marker_count: self
                            .conflict_counts_by_path
                            .get(path)
                            .copied()
                            .unwrap_or(0),
                    }
                }
            }
            UnmergedEntrySummary::AddedByUs
            | UnmergedEntrySummary::DeletedByUs
            | UnmergedEntrySummary::AddedByThem
            | UnmergedEntrySummary::DeletedByThem
            | UnmergedEntrySummary::BothDeleted => ConflictedFileStatus::Manual { entry },
        }
    }
}

async fn load_conflict_details(
    git: &Git,
    repository: &Repository,
    source: ConflictSource,
    conflicted_files_in_index: &[StatusEntry],
) -> Result<ConflictDetails, GitError> {
    let conflict_counts_by_path =
        get_files_with_conflict_markers(git, repository.path.as_path()).await?;
    let binary_file_paths = get_binary_paths(
        git,
        repository,
        source.reference(),
        conflicted_files_in_index,
    )
    .await;
    let binary_file_paths = match source {
        ConflictSource::Merge | ConflictSource::Rebase => binary_file_paths?,
        ConflictSource::WorkingDirectory => binary_file_paths.unwrap_or_default(),
    };
    Ok(ConflictDetails {
        conflict_counts_by_path,
        binary_file_paths: binary_file_paths.into_iter().collect(),
    })
}

pub(crate) async fn get_conflict_details(
    git: &Git,
    repository: &Repository,
    source: Option<ConflictSource>,
    conflicted_files_in_index: &[StatusEntry],
) -> ConflictDetails {
    let Some(source) = source else {
        return ConflictDetails::default();
    };
    load_conflict_details(git, repository, source, conflicted_files_in_index)
        .await
        .unwrap_or_else(|error| {
            log::error!("Unexpected error from git operations in getConflictDetails: {error}");
            ConflictDetails::default()
        })
}
