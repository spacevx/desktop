use desktop_models::Repository;

use crate::{Git, GitCommand, GitError};

const PATH_SEPARATOR: &str = "\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitResetMode {
    Hard,
    Soft,
    Mixed,
}

impl GitResetMode {
    const fn flag(self) -> Option<&'static str> {
        match self {
            Self::Hard => Some("--hard"),
            Self::Soft => Some("--soft"),
            Self::Mixed => None,
        }
    }
}

pub async fn reset(
    git: &Git,
    repository: &Repository,
    mode: GitResetMode,
    reference: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("reset", &repository.path)
        .arg("reset")
        .args(mode.flag())
        .arg(reference);
    git.run(command).await.map(drop)
}

pub async fn reset_paths(
    git: &Git,
    repository: &Repository,
    mode: GitResetMode,
    reference: &str,
    paths: &[&str],
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let command = GitCommand::new("resetPaths", &repository.path)
        .args(["--literal-pathspecs", "reset"])
        .args(mode.flag())
        .arg(reference);
    let command = match mode {
        GitResetMode::Mixed => command
            .args(["--stdin", "-z", "--"])
            .stdin(paths.join(PATH_SEPARATOR)),
        GitResetMode::Hard | GitResetMode::Soft => command.arg("--").args(paths),
    };
    git.run(command).await.map(drop)
}

pub async fn unstage_all(git: &Git, repository: &Repository) -> Result<(), GitError> {
    let command = GitCommand::new("unstageAll", &repository.path).args(["reset", "--", "."]);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
