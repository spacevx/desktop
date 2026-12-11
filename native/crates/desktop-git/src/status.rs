mod conflicts;
mod files;
mod headers;

use desktop_models::{Repository, StatusResult, WorkingDirectoryStatus};

use self::{
    conflicts::{ConflictSource, get_conflict_details},
    files::StatusFiles,
    headers::StatusHeaders,
};
use crate::{
    Git, GitCommand, GitError,
    cherry_pick::is_cherry_pick_head_found,
    merge::{is_merge_head_set, is_squash_msg_set},
    rebase::get_rebase_internal_state,
    status_parser::{StatusEntry, StatusItem, is_conflict_status_code, parse_porcelain_status},
};

const OPERATION_NAME: &str = "getStatus";
const MISSING_REPOSITORY_EXIT_CODE: i32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UntrackedFiles {
    All,
    Configured,
}

impl UntrackedFiles {
    const fn argument(self) -> Option<&'static str> {
        match self {
            Self::All => Some("--untracked-files=all"),
            Self::Configured => None,
        }
    }
}

pub async fn get_status(
    git: &Git,
    repository: &Repository,
    untracked_files: UntrackedFiles,
) -> Result<Option<StatusResult>, GitError> {
    read_status(
        git,
        repository,
        untracked_files,
        &[0, MISSING_REPOSITORY_EXIT_CODE],
    )
    .await
}

pub async fn get_status_or_reject(
    git: &Git,
    repository: &Repository,
    untracked_files: UntrackedFiles,
) -> Result<StatusResult, GitError> {
    read_status(git, repository, untracked_files, &[0])
        .await?
        .ok_or_else(|| GitError::unexpected(OPERATION_NAME, "the repository is missing"))
}

async fn read_status(
    git: &Git,
    repository: &Repository,
    untracked_files: UntrackedFiles,
    success_exit_codes: &[i32],
) -> Result<Option<StatusResult>, GitError> {
    let command = GitCommand::new(OPERATION_NAME, &repository.path)
        .args(["--no-optional-locks", "status"])
        .args(untracked_files.argument())
        .args(["--branch", "--porcelain=2", "-z"])
        .success_exit_codes(success_exit_codes);
    let output = git.run(command).await?;
    if output.exit_code == MISSING_REPOSITORY_EXIT_CODE {
        log::debug!(
            "'git status' returned 128 for '{}' and is likely missing its .git directory",
            repository.path
        );
        return Ok(None);
    }
    let parsed = parse_porcelain_status(&output.stdout)?;
    build_status_result(git, repository, &parsed)
        .await
        .map(Some)
}

fn conflicted_entries(entries: &[&StatusEntry]) -> Vec<StatusEntry> {
    entries
        .iter()
        .filter(|entry| is_conflict_status_code(&entry.status_code))
        .map(|entry| (*entry).clone())
        .collect()
}

async fn build_status_result(
    git: &Git,
    repository: &Repository,
    parsed: &[StatusItem],
) -> Result<StatusResult, GitError> {
    let entries: Vec<&StatusEntry> = parsed.iter().filter_map(StatusItem::entry).collect();
    let is_merge_head_found = is_merge_head_set(repository).await;
    let conflicted_files_in_index = conflicted_entries(&entries);
    let has_conflicted_files = !conflicted_files_in_index.is_empty();
    let rebase_internal_state = get_rebase_internal_state(repository).await;
    let source = if is_merge_head_found {
        Some(ConflictSource::Merge)
    } else if rebase_internal_state.is_some() {
        Some(ConflictSource::Rebase)
    } else if has_conflicted_files {
        Some(ConflictSource::WorkingDirectory)
    } else {
        None
    };
    let conflict_details =
        get_conflict_details(git, repository, source, &conflicted_files_in_index).await;

    let mut files = StatusFiles::default();
    for entry in entries {
        files.add(entry, &conflict_details)?;
    }
    let headers = StatusHeaders::parse(parsed.iter().filter_map(StatusItem::header));
    let working_directory = WorkingDirectoryStatus::from_files(files.into_files());

    Ok(StatusResult {
        current_branch: headers.current_branch,
        current_upstream_branch: headers.current_upstream_branch,
        current_tip: headers.current_tip,
        branch_ahead_behind: headers.branch_ahead_behind,
        is_merge_head_found,
        rebase_internal_state,
        working_directory,
        is_cherry_pick_head_found: is_cherry_pick_head_found(repository).await,
        is_squash_message_found: is_squash_msg_set(repository).await,
        has_conflicted_files,
    })
}

#[cfg(test)]
mod tests;
