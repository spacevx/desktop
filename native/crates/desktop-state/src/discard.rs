use std::{
    collections::HashMap,
    hash::BuildHasher,
    path::{Path, PathBuf},
    sync::Arc,
};

use desktop_git::{
    Git, GitResetMode, NoRenameIndexStatus, checkout_index, discard_changes_from_selection,
    get_index_changes, list_submodules, reset_paths, reset_submodule_paths,
};
use desktop_models::{
    AppFileStatusDetail, AppFileStatusKind, DiffSelection, Repository, TextDiff,
    WorkingDirectoryFileChange,
};
use desktop_win::recycle_bin::RecycleBinError;

use crate::StateError;

const GIT_SEPARATOR: char = '/';

pub type Recycler = fn(&Path) -> Result<(), RecycleBinError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecycleFailure {
    Ask,
    DeletePermanently,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardMode {
    MoveToRecycleBin(RecycleFailure),
    DeletePermanently,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardOutcome {
    Discarded,
    NeedsPermanentDeletion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardScope {
    Selected,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmationSetting {
    Shown,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscardRequest {
    pub files: Vec<WorkingDirectoryFileChange>,
    pub scope: DiscardScope,
    pub setting: ConfirmationSetting,
}

pub const MAXIMUM_LISTED_DISCARD_FILES: usize = 10;

impl DiscardRequest {
    pub fn listed_files(&self) -> Option<&[WorkingDirectoryFileChange]> {
        (self.files.len() <= MAXIMUM_LISTED_DISCARD_FILES).then_some(self.files.as_slice())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscardSelectionRequest {
    pub file: WorkingDirectoryFileChange,
    pub diff: Arc<TextDiff>,
    pub selection: DiffSelection,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscardPaths {
    pub checkout: Vec<String>,
    pub reset: Vec<String>,
}

pub fn discard_paths(files: &[WorkingDirectoryFileChange]) -> DiscardPaths {
    let mut paths = DiscardPaths::default();
    for file in files {
        match &file.status.detail {
            AppFileStatusDetail::Copied { old_path, .. }
            | AppFileStatusDetail::Renamed { old_path, .. } => {
                paths.reset.push(file.path.clone());
                paths.checkout.push(old_path.clone());
                paths.reset.push(old_path.clone());
            }
            AppFileStatusDetail::New
            | AppFileStatusDetail::Modified
            | AppFileStatusDetail::Deleted
            | AppFileStatusDetail::Conflicted(_)
            | AppFileStatusDetail::Untracked => {
                paths.checkout.push(file.path.clone());
                paths.reset.push(file.path.clone());
            }
        }
    }
    paths
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NecessaryPaths {
    pub submodules: Vec<String>,
    pub reset: Vec<String>,
    pub checkout: Vec<String>,
}

pub fn necessary_paths<S: BuildHasher>(
    paths: &DiscardPaths,
    submodules: &[String],
    index_changes: &HashMap<String, NoRenameIndexStatus, S>,
) -> NecessaryPaths {
    let reset = paths
        .reset
        .iter()
        .filter(|path| index_changes.contains_key(*path))
        .cloned()
        .collect();
    let submodule_paths: Vec<String> = paths
        .checkout
        .iter()
        .filter(|path| submodules.contains(path))
        .cloned()
        .collect();
    let checkout = paths
        .checkout
        .iter()
        .filter(|path| {
            !submodule_paths.contains(path)
                || index_changes.get(*path) != Some(&NoRenameIndexStatus::Added)
        })
        .cloned()
        .collect();
    NecessaryPaths {
        submodules: submodule_paths,
        reset,
        checkout,
    }
}

pub fn absolute_path(repository: &Path, relative: &str) -> PathBuf {
    relative
        .split(GIT_SEPARATOR)
        .fold(repository.to_path_buf(), |path, component| {
            path.join(component)
        })
}

async fn remove_if_untracked(
    file: &WorkingDirectoryFileChange,
    path: &Path,
) -> Result<(), StateError> {
    if file.kind() == AppFileStatusKind::Untracked {
        async_fs::remove_file(path).await.map_err(|error| {
            StateError::Message(format!("Could not remove {}: {error}", file.path))
        })?;
    }
    Ok(())
}

async fn remove_files(
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    submodules: &[String],
    mode: DiscardMode,
    recycle: Recycler,
) -> Result<DiscardOutcome, StateError> {
    for file in files {
        if file.kind() == AppFileStatusKind::Deleted || submodules.contains(&file.path) {
            continue;
        }
        let path = absolute_path(repository.path.as_path(), &file.path);
        match mode {
            DiscardMode::MoveToRecycleBin(failure) => {
                if let Err(error) = recycle(&path) {
                    log::info!("Could not move {} to the Recycle Bin: {error}", file.path);
                    match failure {
                        RecycleFailure::Ask => return Ok(DiscardOutcome::NeedsPermanentDeletion),
                        RecycleFailure::DeletePermanently => {
                            remove_if_untracked(file, &path).await?;
                        }
                    }
                }
            }
            DiscardMode::DeletePermanently => remove_if_untracked(file, &path).await?,
        }
    }
    Ok(DiscardOutcome::Discarded)
}

fn as_strs(paths: &[String]) -> Vec<&str> {
    paths.iter().map(String::as_str).collect()
}

pub async fn discard_changes(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    mode: DiscardMode,
    recycle: Recycler,
) -> Result<DiscardOutcome, StateError> {
    let submodules: Vec<String> = list_submodules(git, repository)
        .await?
        .into_iter()
        .map(|submodule| submodule.path)
        .collect();
    let outcome = remove_files(repository, files, &submodules, mode, recycle).await?;
    if outcome == DiscardOutcome::NeedsPermanentDeletion {
        return Ok(outcome);
    }
    let index_changes = get_index_changes(git, repository).await?;
    let paths = necessary_paths(&discard_paths(files), &submodules, &index_changes);
    reset_submodule_paths(git, repository, &as_strs(&paths.submodules)).await?;
    let reset = as_strs(&paths.reset);
    reset_paths(git, repository, GitResetMode::Mixed, "HEAD", &reset).await?;
    checkout_index(git, repository, &as_strs(&paths.checkout)).await?;
    Ok(DiscardOutcome::Discarded)
}

pub async fn discard_selection(
    git: &Git,
    repository: &Repository,
    request: &DiscardSelectionRequest,
) -> Result<(), StateError> {
    discard_changes_from_selection(
        git,
        repository,
        &request.file.path,
        &request.diff,
        &request.selection,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
