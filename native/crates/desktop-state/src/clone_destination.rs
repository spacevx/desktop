use std::{
    fs, io,
    path::{Path, PathBuf},
};

use desktop_git::{RepositoryIdentifier, parse_remote, parse_repository_identifier};

const DOT_COM_URL: &str = "https://github.com";
const GIT_SUFFIX: &str = ".git";

const URL_SEPARATORS: [char; 2] = ['/', '\\'];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneDestinationProblem {
    ContainsFiles,
    IsFile,
    Unreadable,
}

impl CloneDestinationProblem {
    pub const fn message(self) -> &'static str {
        match self {
            Self::ContainsFiles => {
                "This folder contains files. Git can only clone to empty folders."
            }
            Self::IsFile => {
                "There is already a file with this name. Git can only clone to a folder."
            }
            Self::Unreadable => "Unable to read path on disk. Please check the path and try again.",
        }
    }
}

fn clone_name(identifier: Option<&RepositoryIdentifier>) -> Option<&str> {
    desktop_git::sanitize_clone_name(&identifier?.name)
}

fn parent_or_self(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

pub fn clone_path_for_url(
    current: &Path,
    previous: Option<&RepositoryIdentifier>,
    parsed: Option<&RepositoryIdentifier>,
) -> PathBuf {
    let directory = match previous {
        Some(_) => parent_or_self(current),
        None => current,
    };
    match clone_name(parsed) {
        Some(name) => directory.join(name),
        None => directory.to_path_buf(),
    }
}

pub fn clone_path_in_directory(
    directory: &Path,
    identifier: Option<&RepositoryIdentifier>,
) -> PathBuf {
    match clone_name(identifier) {
        Some(name) => directory.join(name),
        None => directory.to_path_buf(),
    }
}

fn is_owner_name(name: &str) -> bool {
    let is_allowed = |character: char| character.is_ascii_alphanumeric() || character == '-';
    !name.is_empty() && name.chars().all(is_allowed)
}

fn is_repository_name(name: &str) -> bool {
    let is_allowed =
        |character: char| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.');
    name.chars()
        .any(|character| character.is_ascii_alphanumeric())
        && name.chars().all(is_allowed)
}

pub(crate) fn cloned_repository_name(url: &str) -> &str {
    let trimmed = url.trim_end_matches(URL_SEPARATORS);
    let name = trimmed.rsplit(URL_SEPARATORS).next().unwrap_or(trimmed);
    name.strip_suffix(GIT_SUFFIX).unwrap_or(name)
}

pub fn clone_url(entered: &str) -> String {
    let entered = entered.trim();
    if parse_remote(entered).is_some() {
        return entered.to_owned();
    }
    match parse_repository_identifier(entered) {
        Some(identifier)
            if identifier.hostname.is_none()
                && is_owner_name(&identifier.owner)
                && is_repository_name(&identifier.name) =>
        {
            let name = identifier
                .name
                .strip_suffix(GIT_SUFFIX)
                .unwrap_or(&identifier.name);
            format!("{DOT_COM_URL}/{}/{name}{GIT_SUFFIX}", identifier.owner)
        }
        Some(_) | None => entered.to_owned(),
    }
}

fn problem_for(error: &io::Error) -> Option<CloneDestinationProblem> {
    let kind = error.kind();
    if kind == io::ErrorKind::NotFound {
        None
    } else if kind == io::ErrorKind::NotADirectory {
        Some(CloneDestinationProblem::IsFile)
    } else {
        Some(CloneDestinationProblem::Unreadable)
    }
}

pub fn clone_destination_problem(path: &Path) -> Option<CloneDestinationProblem> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => return Some(CloneDestinationProblem::IsFile),
        Ok(_) => {}
        Err(error) => return problem_for(&error),
    }
    match fs::read_dir(path) {
        Ok(mut entries) => entries
            .next()
            .map(|_| CloneDestinationProblem::ContainsFiles),
        Err(error) => problem_for(&error),
    }
}

#[cfg(test)]
mod tests;
