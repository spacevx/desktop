use std::{
    io,
    path::{Path, PathBuf},
};

use desktop_git::{
    Git, RepositoryType, UntrackedFiles, create_commit, get_repository_type, get_status_or_reject,
    init_git_repository,
};
use desktop_models::{Repository, RepositoryPath};

use crate::{StateError, repositories::is_same_path};

const README_NAME: &str = "README.md";
const GIT_ATTRIBUTES_NAME: &str = ".gitattributes";
const GIT_ATTRIBUTES_CONTENTS: &str =
    "# Auto detect text files and perform LF normalization\n* text=auto\n";
const GIT_DIRECTORY: &str = ".git";
const GIT_DESCRIPTION_NAME: &str = "description";
const INITIAL_COMMIT_MESSAGE: &str = "Initial commit";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadmeChoice {
    #[default]
    Skip,
    Create,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewRepository {
    pub path: PathBuf,
    pub name: String,
    pub description: String,
    pub readme: ReadmeChoice,
}

#[derive(Debug)]
pub enum RepositoryCreation {
    Created { warnings: Vec<StateError> },
    DirectoryNotWritable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CreationDestination {
    #[default]
    Free,
    Repository,
    SubfolderOfRepository,
}

async fn has_git_directory(path: &Path) -> bool {
    async_fs::metadata(path.join(GIT_DIRECTORY))
        .await
        .is_ok_and(|metadata| metadata.is_dir())
}

pub async fn creation_destination(git: &Git, path: &Path) -> CreationDestination {
    let kind = match get_repository_type(git, path).await {
        Ok(kind) => kind,
        Err(error) => {
            log::error!("Unable to determine repository type: {error}");
            return CreationDestination::Free;
        }
    };
    match kind {
        RepositoryType::Bare => CreationDestination::Repository,
        RepositoryType::Unsafe { .. } if has_git_directory(path).await => {
            CreationDestination::Repository
        }
        RepositoryType::Regular {
            top_level_working_directory,
            ..
        } if is_same_path(&top_level_working_directory, path) => CreationDestination::Repository,
        RepositoryType::Regular { .. } => CreationDestination::SubfolderOfRepository,
        RepositoryType::Missing | RepositoryType::Unsafe { .. } => CreationDestination::Free,
    }
}

fn failure(action: &str, path: &Path, error: &io::Error) -> StateError {
    StateError::Message(format!("Could not {action} {}: {error}", path.display()))
}

fn readme_contents(name: &str, description: &str) -> String {
    format!("# {name}\n{description}\n")
}

async fn write_readme(new: &NewRepository) -> Result<(), StateError> {
    let path = new.path.join(README_NAME);
    async_fs::write(&path, readme_contents(&new.name, &new.description))
        .await
        .map_err(|error| failure("write", &path, &error))
}

async fn write_description(new: &NewRepository) -> Result<(), StateError> {
    let path = new.path.join(GIT_DIRECTORY).join(GIT_DESCRIPTION_NAME);
    async_fs::write(&path, &new.description)
        .await
        .map_err(|error| failure("write", &path, &error))
}

async fn write_git_attributes(new: &NewRepository) -> Result<(), StateError> {
    let path = new.path.join(GIT_ATTRIBUTES_NAME);
    if async_fs::metadata(&path).await.is_ok() {
        return Ok(());
    }
    async_fs::write(&path, GIT_ATTRIBUTES_CONTENTS)
        .await
        .map_err(|error| failure("write", &path, &error))
}

async fn write_initial_files(new: &NewRepository) -> Vec<StateError> {
    let mut warnings = Vec::new();
    if new.readme == ReadmeChoice::Create {
        warnings.extend(write_readme(new).await.err());
    }
    if !new.description.is_empty() {
        warnings.extend(write_description(new).await.err());
    }
    warnings.extend(write_git_attributes(new).await.err());
    warnings
}

async fn commit_initial_files(
    git: &Git,
    repository: &Repository,
) -> Result<Option<StateError>, StateError> {
    let status = get_status_or_reject(git, repository, UntrackedFiles::All).await?;
    let files = status.working_directory.files();
    if files.is_empty() {
        return Ok(None);
    }
    let committed = create_commit(git, repository, INITIAL_COMMIT_MESSAGE, files, &[]).await;
    Ok(committed.err().map(StateError::from))
}

pub async fn create_repository(
    git: &Git,
    new: &NewRepository,
) -> Result<RepositoryCreation, StateError> {
    if let Err(error) = async_fs::create_dir_all(&new.path).await {
        if error.kind() == io::ErrorKind::PermissionDenied {
            return Ok(RepositoryCreation::DirectoryNotWritable);
        }
        return Err(failure("create the directory", &new.path, &error));
    }
    init_git_repository(git, &new.path).await?;
    let repository = Repository::unsaved(RepositoryPath::new(&new.path)?);

    let mut warnings = write_initial_files(new).await;
    warnings.extend(commit_initial_files(git, &repository).await?);
    Ok(RepositoryCreation::Created { warnings })
}

#[cfg(test)]
mod tests;
