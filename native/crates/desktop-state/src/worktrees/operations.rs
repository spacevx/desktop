use std::path::{Path, PathBuf};

use desktop_git::{
    AddWorktreeOptions, Git, RepositoryType, WorktreeRemoval, add_worktree,
    find_main_worktree_path, get_repository_type, list_worktrees, move_worktree, remove_worktree,
};
use desktop_models::{Repository, RepositoryPath, WorktreeEntry};
use desktop_storage::repositories::{self, RepositoryLocation};

use crate::{StateError, Storage};

const VERBATIM_PREFIX: &str = r"\\?\";
const VERBATIM_UNC_PREFIX: &str = r"\\?\UNC\";
const UNC_PREFIX: &str = r"\\";
const MISSING_MAIN_WORKTREE: &str = "Could not find main worktree";
const MISSING_NEW_WORKTREE: &str = "Failed to find the newly created worktree";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorktreeChange {
    pub repository: Repository,
    pub previous_id: i64,
}

fn simplified(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(VERBATIM_UNC_PREFIX) {
        return PathBuf::from(format!("{UNC_PREFIX}{rest}"));
    }
    match text.strip_prefix(VERBATIM_PREFIX) {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

pub async fn canonical_mutation_path(path: &Path) -> PathBuf {
    if let Ok(canonical) = async_fs::canonicalize(path).await {
        return simplified(canonical);
    }
    let mut missing = Vec::new();
    let mut ancestor = path;
    while let (Some(parent), Some(name)) = (ancestor.parent(), ancestor.file_name()) {
        missing.push(name.to_os_string());
        if let Ok(canonical) = async_fs::canonicalize(parent).await {
            let mut resolved = simplified(canonical);
            resolved.extend(missing.iter().rev());
            return resolved;
        }
        ancestor = parent;
    }
    path.to_path_buf()
}

fn invalid_worktree(path: &Path) -> StateError {
    StateError::Message(format!(
        "The worktree path '{}' does not appear to be a valid Git repository.",
        path.display()
    ))
}

async fn location_of(
    git: &Git,
    repository: &Repository,
    worktree_path: &Path,
) -> Result<RepositoryLocation, StateError> {
    let repository_type = get_repository_type(git, worktree_path)
        .await
        .unwrap_or_else(|error| {
            log::error!("Could not determine repository type: {error}");
            RepositoryType::Missing
        });
    let (git_dir, is_missing) = match repository_type {
        RepositoryType::Regular { git_dir, .. } => (Some(git_dir), false),
        RepositoryType::Unsafe { .. } => (repository.git_dir.clone(), true),
        RepositoryType::Bare | RepositoryType::Missing => {
            return Err(invalid_worktree(worktree_path));
        }
    };
    let main = if is_missing {
        None
    } else {
        find_main_worktree_path(git, worktree_path)
            .await
            .unwrap_or_else(|error| {
                log::error!(
                    "Could not list worktrees in '{}': {error}",
                    worktree_path.display()
                );
                None
            })
    };
    Ok(RepositoryLocation {
        path: RepositoryPath::new(worktree_path)?,
        git_dir,
        main_worktree_path: main.or_else(|| repository.main_worktree_path.clone()),
        is_missing,
    })
}

fn record_location(
    storage: &Storage,
    repository: &Repository,
    location: &RepositoryLocation,
) -> Result<Repository, StateError> {
    storage.run(|database| {
        let existing = repositories::find_by_path(database, location.path.as_path())?;
        if let Some(existing) = existing {
            return Ok(existing);
        }
        repositories::update_location(database, repository.id, location)?;
        let updated = repositories::get(database, repository.id)?;
        Ok(updated.unwrap_or_else(|| repository.clone()))
    })
}

pub async fn switch_worktree(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
    worktree_path: &Path,
) -> Result<WorktreeChange, StateError> {
    let location = location_of(git, repository, worktree_path).await?;
    Ok(WorktreeChange {
        repository: record_location(storage, repository, &location)?,
        previous_id: repository.id,
    })
}

pub async fn add_worktree_and_switch(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
    path: &Path,
    options: &AddWorktreeOptions,
) -> Result<WorktreeChange, StateError> {
    let canonical = canonical_mutation_path(path).await;
    add_worktree(git, repository, &canonical, options).await?;
    let created: PathBuf = canonical.components().collect();
    let worktrees = list_worktrees(git, repository.path.as_path()).await?;
    let worktree = worktrees
        .into_iter()
        .find(|worktree| worktree.path == created)
        .ok_or_else(|| StateError::Message(MISSING_NEW_WORKTREE.to_owned()))?;
    switch_worktree(git, storage, repository, &worktree.path).await
}

pub async fn main_and_current(
    git: &Git,
    repository: &Repository,
) -> Result<(WorktreeEntry, Option<WorktreeEntry>), StateError> {
    let worktrees = list_worktrees(git, repository.path.as_path()).await?;
    let current = worktrees
        .iter()
        .find(|worktree| worktree.path == repository.path.as_path())
        .cloned();
    let main = worktrees
        .into_iter()
        .find(WorktreeEntry::is_main)
        .ok_or_else(|| StateError::Message(MISSING_MAIN_WORKTREE.to_owned()))?;
    Ok((main, current))
}

pub async fn is_still_missing(
    git: &Git,
    repository: &Repository,
    worktree_path: &Path,
) -> Result<bool, StateError> {
    let worktrees = list_worktrees(git, repository.path.as_path()).await?;
    Ok(worktrees
        .iter()
        .any(|worktree| worktree.path == worktree_path && worktree.is_prunable))
}

pub async fn delete_worktree_folder(
    git: &Git,
    repository: &Repository,
    worktree_path: &Path,
    removal: WorktreeRemoval,
) -> Result<(), StateError> {
    Ok(remove_worktree(git, repository.path.as_path(), worktree_path, removal).await?)
}

pub async fn move_worktree_folder(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
    worktree_path: &Path,
    new_path: &Path,
) -> Result<Option<Repository>, StateError> {
    move_worktree(git, repository, worktree_path, new_path).await?;
    if repository.path.as_path() != worktree_path {
        return Ok(None);
    }
    let location = RepositoryLocation {
        path: RepositoryPath::new(new_path)?,
        git_dir: repository.git_dir.clone(),
        main_worktree_path: repository.main_worktree_path.clone(),
        is_missing: repository.is_missing,
    };
    Ok(Some(record_location(storage, repository, &location)?))
}
