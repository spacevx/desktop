use std::path::{Path, PathBuf};

use desktop_models::{Repository, WorktreeEntry, WorktreeKind};

use crate::{Git, GitCommand, GitError};

const BLOCK_SEPARATOR: &str = "\0\0";
const FIELD_SEPARATOR: char = '\0';
const WORKTREE_PREFIX: &str = "worktree ";
const HEAD_PREFIX: &str = "HEAD ";
const BRANCH_PREFIX: &str = "branch ";
const DETACHED: &str = "detached";
const LOCKED: &str = "locked";
const PRUNABLE: &str = "prunable";
const LIST_ARGUMENTS: [&str; 4] = ["worktree", "list", "--porcelain", "-z"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddWorktreeOptions {
    pub create_branch: Option<String>,
    pub commitish: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorktreeRemoval {
    #[default]
    Normal,
    Force,
}

fn normalized(path: &str) -> PathBuf {
    Path::new(path).components().collect()
}

fn is_flag(line: &str, flag: &str) -> bool {
    line == flag
        || line
            .strip_prefix(flag)
            .is_some_and(|reason| reason.starts_with(' '))
}

fn parse_block(block: &str, kind: WorktreeKind) -> WorktreeEntry {
    let mut entry = WorktreeEntry {
        path: PathBuf::new(),
        head: String::new(),
        branch: None,
        is_detached: false,
        kind,
        is_locked: false,
        is_prunable: false,
    };
    for line in block.split(FIELD_SEPARATOR) {
        if let Some(path) = line.strip_prefix(WORKTREE_PREFIX) {
            entry.path = normalized(path);
        } else if let Some(head) = line.strip_prefix(HEAD_PREFIX) {
            head.clone_into(&mut entry.head);
        } else if let Some(branch) = line.strip_prefix(BRANCH_PREFIX) {
            entry.branch = Some(branch.to_owned());
        } else if line == DETACHED {
            entry.is_detached = true;
        } else if is_flag(line, LOCKED) {
            entry.is_locked = true;
        } else if is_flag(line, PRUNABLE) {
            entry.is_prunable = true;
        }
    }
    entry
}

pub fn parse_worktree_porcelain_output(stdout: &str) -> Vec<WorktreeEntry> {
    if stdout.trim().is_empty() {
        return Vec::new();
    }
    let stdout = stdout.strip_suffix(FIELD_SEPARATOR).unwrap_or(stdout);
    stdout
        .split(BLOCK_SEPARATOR)
        .enumerate()
        .map(|(index, block)| {
            let kind = if index == 0 {
                WorktreeKind::Main
            } else {
                WorktreeKind::Linked
            };
            parse_block(block, kind)
        })
        .collect()
}

pub async fn list_worktrees(git: &Git, path: &Path) -> Result<Vec<WorktreeEntry>, GitError> {
    let command = GitCommand::new("listWorktrees", path).args(LIST_ARGUMENTS);
    let output = git.run(command).await?;
    Ok(parse_worktree_porcelain_output(&output.stdout_text()))
}

pub async fn list_worktrees_from_git_dir(
    git: &Git,
    git_dir: &Path,
) -> Result<Vec<WorktreeEntry>, GitError> {
    let command = GitCommand::new("listWorktreesFromGitDir", git_dir)
        .arg("--git-dir")
        .arg(git_dir)
        .args(LIST_ARGUMENTS);
    let output = git.run(command).await?;
    Ok(parse_worktree_porcelain_output(&output.stdout_text()))
}

fn main_path_of(worktrees: Vec<WorktreeEntry>) -> Option<PathBuf> {
    worktrees
        .into_iter()
        .find(WorktreeEntry::is_main)
        .map(|worktree| worktree.path)
}

pub async fn resolve_main_worktree_path(
    git: &Git,
    repository: &Repository,
) -> Result<Option<PathBuf>, GitError> {
    let path = repository.path.as_path();
    if repository.main_worktree_path.as_deref() == Some(path) {
        return Ok(None);
    }
    if let Some(recorded) = &repository.main_worktree_path
        && async_fs::metadata(recorded).await.is_ok()
    {
        return Ok(Some(recorded.clone()));
    }
    let Some(git_dir) = &repository.git_dir else {
        return Ok(None);
    };
    let main = main_path_of(list_worktrees_from_git_dir(git, git_dir).await?);
    Ok(main.filter(|main| main.as_path() != path))
}

pub async fn find_main_worktree_path(git: &Git, path: &Path) -> Result<Option<PathBuf>, GitError> {
    Ok(main_path_of(list_worktrees(git, path).await?))
}

pub async fn add_worktree(
    git: &Git,
    repository: &Repository,
    path: &Path,
    options: &AddWorktreeOptions,
) -> Result<(), GitError> {
    let mut command = GitCommand::new("addWorktree", &repository.path).args(["worktree", "add"]);
    if let Some(branch) = options.create_branch.as_deref().filter(|b| !b.is_empty()) {
        command = command.arg("-b").arg(branch);
    }
    command = command.arg("--").arg(path);
    if let Some(commitish) = options.commitish.as_deref().filter(|c| !c.is_empty()) {
        command = command.arg(commitish);
    }
    git.run(command).await.map(drop)
}

pub async fn remove_worktree(
    git: &Git,
    repository_path: &Path,
    worktree_path: &Path,
    removal: WorktreeRemoval,
) -> Result<(), GitError> {
    let mut command =
        GitCommand::new("removeWorktree", repository_path).args(["worktree", "remove"]);
    command = match removal {
        WorktreeRemoval::Normal => command,
        WorktreeRemoval::Force => command.arg("--force"),
    };
    git.run(command.arg(worktree_path)).await.map(drop)
}

pub async fn move_worktree(
    git: &Git,
    repository: &Repository,
    old_path: &Path,
    new_path: &Path,
) -> Result<(), GitError> {
    let main = find_main_worktree_path(git, repository.path.as_path())
        .await?
        .ok_or_else(|| {
            GitError::Refused("Could not determine the main worktree of the repository".to_owned())
        })?;
    let command = GitCommand::new("moveWorktree", main)
        .args(["worktree", "move", "--"])
        .arg(old_path)
        .arg(new_path);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
