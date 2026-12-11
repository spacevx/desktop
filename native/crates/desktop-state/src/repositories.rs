use std::path::{Path, PathBuf};

use desktop_git::{Git, RepositoryType, get_repository_type};
use desktop_models::{Repository, RepositoryPath};
use desktop_storage::{
    Database, StorageError, preferences,
    repositories::{self, NewRepository},
};

use crate::{StateError, Storage};

const LAST_SELECTED_REPOSITORY_KEY: &str = "last-selected-repository-id";
const MAXIMUM_INVALID_PATHS_TO_DISPLAY: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddedRepositories {
    pub repositories: Vec<Repository>,
    pub invalid_paths: Vec<PathBuf>,
}

impl AddedRepositories {
    pub fn invalid_paths_message(&self) -> Option<String> {
        match self.invalid_paths.as_slice() {
            [] => None,
            [path] => Some(format!("{} isn't a Git repository.", path.display())),
            paths => Some(listed_paths_message(paths)),
        }
    }
}

fn listed_paths_message(paths: &[PathBuf]) -> String {
    let listed: Vec<String> = paths
        .iter()
        .take(MAXIMUM_INVALID_PATHS_TO_DISPLAY)
        .map(|path| format!("- {}", path.display()))
        .collect();
    let hidden = paths.len().saturating_sub(MAXIMUM_INVALID_PATHS_TO_DISPLAY);
    let suffix = if hidden > 0 {
        format!("\n\n(and {hidden} more)")
    } else {
        String::new()
    };
    format!(
        "The following paths aren't Git repositories:\n\n{}{suffix}",
        listed.join("\n")
    )
}

fn normalized(path: &Path) -> String {
    let components: PathBuf = path.components().collect();
    components.to_string_lossy().to_lowercase()
}

pub(crate) fn is_same_path(left: &Path, right: &Path) -> bool {
    normalized(left) == normalized(right)
}

pub fn match_existing_repository<'a>(
    repositories: &'a [Repository],
    path: &Path,
) -> Option<&'a Repository> {
    let needle = normalized(path);
    repositories
        .iter()
        .find(|repository| normalized(repository.path.as_path()) == needle)
}

fn insert_or_get(database: &Database, new: &NewRepository) -> Result<Repository, StorageError> {
    let existing = repositories::all(database)?;
    if let Some(repository) = match_existing_repository(&existing, new.path.as_path()) {
        return Ok(repository.clone());
    }
    repositories::insert(database, new)
}

fn new_repository(path: &Path, repository_type: RepositoryType) -> Option<NewRepository> {
    match repository_type {
        RepositoryType::Regular {
            top_level_working_directory,
            git_dir,
        } => {
            let path = RepositoryPath::new(top_level_working_directory).ok()?;
            let mut new = NewRepository::new(path);
            new.git_dir = Some(git_dir);
            Some(new)
        }
        RepositoryType::Unsafe { .. } => {
            let mut new = NewRepository::new(RepositoryPath::new(path).ok()?);
            new.is_missing = true;
            Some(new)
        }
        RepositoryType::Bare | RepositoryType::Missing => None,
    }
}

pub async fn add_repositories(
    git: &Git,
    storage: &Storage,
    paths: &[PathBuf],
) -> Result<AddedRepositories, StateError> {
    let mut added = AddedRepositories::default();
    for path in paths {
        let repository_type = get_repository_type(git, path)
            .await
            .unwrap_or_else(|error| {
                log::error!("Could not determine repository type: {error}");
                RepositoryType::Missing
            });
        match new_repository(path, repository_type) {
            Some(new) => {
                let repository = storage.run(|database| insert_or_get(database, &new))?;
                added.repositories.push(repository);
            }
            None => added.invalid_paths.push(path.clone()),
        }
    }
    Ok(added)
}

pub fn load_repositories(storage: &Storage) -> Result<Vec<Repository>, StateError> {
    let mut all = storage.run(repositories::all)?;
    all.sort_by_cached_key(|repository| repository.display_name().to_lowercase());
    Ok(all)
}

pub fn remove_repository(storage: &Storage, id: i64) -> Result<(), StateError> {
    storage.run(|database| repositories::delete(database, id).map(drop))
}

pub fn last_selected_repository_id(storage: &Storage) -> Result<Option<i64>, StateError> {
    storage.run(|database| preferences::get_integer(database, LAST_SELECTED_REPOSITORY_KEY))
}

pub fn remember_selected_repository(storage: &Storage, id: Option<i64>) -> Result<(), StateError> {
    storage.run(|database| match id {
        Some(id) => preferences::set_integer(database, LAST_SELECTED_REPOSITORY_KEY, id),
        None => preferences::remove(database, LAST_SELECTED_REPOSITORY_KEY),
    })
}

#[cfg(test)]
mod tests;
