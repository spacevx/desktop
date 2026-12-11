use std::collections::BTreeMap;

use desktop_models::{
    AppFileStatusKind, Branch, CommitOneLine, ManualConflictResolution, Repository,
    WorkingDirectoryFileChange,
};

use super::{
    REBASE_HEAD, get_rebase_snapshot,
    progress::{RebaseProgressCallback, RebaseProgressParser},
};
use crate::{
    Git, GitCommand, GitError, GitErrorKind, GitOutput, get_commits_between_commits, git_dir,
    stage_files, stage_manual_conflict_resolution,
    status::{UntrackedFiles, get_status},
};

pub const REBASE_BACKEND_ARGUMENTS: [&str; 2] = ["-c", "rebase.backend=merge"];
const UP_TO_DATE_PREFIX: &str = "current branch ";
const UP_TO_DATE_SUFFIX: &str = " is up to date.";
const NO_OP_EDITOR: &str = ":";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RebaseResult {
    CompletedWithoutError,
    AlreadyUpToDate,
    ConflictsEncountered,
    OutstandingFilesNotStaged,
    Aborted,
    Error,
}

fn is_up_to_date_message(stdout: &str) -> bool {
    let message = stdout.trim().to_lowercase();
    message
        .strip_prefix(UP_TO_DATE_PREFIX)
        .and_then(|rest| rest.strip_suffix(UP_TO_DATE_SUFFIX))
        .is_some_and(|branch| !branch.is_empty() && !branch.contains(' '))
}

fn parse_rebase_result(output: &GitOutput) -> Result<RebaseResult, GitError> {
    if output.exit_code == 0 {
        if is_up_to_date_message(&output.stdout_text()) {
            return Ok(RebaseResult::AlreadyUpToDate);
        }
        return Ok(RebaseResult::CompletedWithoutError);
    }
    if output.error == Some(GitErrorKind::RebaseConflicts) {
        return Ok(RebaseResult::ConflictsEncountered);
    }
    if output.error == Some(GitErrorKind::UnresolvedConflicts) {
        return Ok(RebaseResult::OutstandingFilesNotStaged);
    }
    Err(GitError::unexpected(
        "rebase",
        format!("Unhandled result found: exit code {}", output.exit_code),
    ))
}

fn with_progress(
    command: GitCommand,
    commits: Vec<CommitOneLine>,
    mut callback: RebaseProgressCallback,
) -> GitCommand {
    let parser = RebaseProgressParser::new(commits);
    command.on_stderr_line(move |line| {
        if let Some(progress) = parser.parse(line) {
            callback(progress);
        }
    })
}

pub async fn rebase(
    git: &Git,
    repository: &Repository,
    base_branch: &Branch,
    target_branch: &Branch,
    progress: Option<RebaseProgressCallback>,
) -> Result<RebaseResult, GitError> {
    let command = GitCommand::new("rebase", &repository.path)
        .args(REBASE_BACKEND_ARGUMENTS)
        .args(["rebase", "--"])
        .args([base_branch.name.as_str(), target_branch.name.as_str()])
        .expected_errors(&[GitErrorKind::RebaseConflicts]);
    let command = match progress {
        Some(callback) => {
            let commits =
                get_commits_between_commits(git, repository, &base_branch.tip, &target_branch.tip)
                    .await?;
            let Some(commits) = commits else {
                log::warn!(
                    "Unable to rebase these branches because one or both of the refs do not exist in the repository"
                );
                return Ok(RebaseResult::Error);
            };
            with_progress(command, commits, callback)
        }
        None => command,
    };
    let output = git.run(command).await?;
    parse_rebase_result(&output)
}

pub async fn abort_rebase(git: &Git, repository: &Repository) -> Result<(), GitError> {
    let command = GitCommand::new("abortRebase", &repository.path).args(["rebase", "--abort"]);
    git.run(command).await.map(drop)
}

fn is_tracked(file: &WorkingDirectoryFileChange) -> bool {
    file.kind() != AppFileStatusKind::Untracked
}

async fn stage_resolutions(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    manual_resolutions: &BTreeMap<String, ManualConflictResolution>,
) -> Result<(), GitError> {
    for (path, resolution) in manual_resolutions {
        match files.iter().find(|file| &file.path == path) {
            Some(file) => {
                stage_manual_conflict_resolution(git, repository, file, *resolution).await?;
            }
            None => log::error!(
                "[continueRebase] couldn't find file {path} even though there's a manual resolution for it"
            ),
        }
    }
    let other_files = files
        .iter()
        .filter(|file| is_tracked(file) && !manual_resolutions.contains_key(&file.path));
    stage_files(git, repository, other_files).await
}

async fn read_rebase_head(repository: &Repository) -> Option<String> {
    match git_dir::read_text(repository, REBASE_HEAD).await {
        Ok(text) => Some(text.trim().to_owned()),
        Err(error) => {
            log::warn!(
                "[rebase] a problem was encountered reading .git/REBASE_HEAD, so it is unsafe to continue rebasing: {error}"
            );
            None
        }
    }
}

pub async fn continue_rebase(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    manual_resolutions: &BTreeMap<String, ManualConflictResolution>,
    progress: Option<RebaseProgressCallback>,
) -> Result<RebaseResult, GitError> {
    stage_resolutions(git, repository, files, manual_resolutions).await?;
    let Some(status) = get_status(git, repository, UntrackedFiles::Configured).await? else {
        log::warn!("[continueRebase] unable to get status after staging changes");
        return Ok(RebaseResult::Aborted);
    };
    let Some(rebase_head) = read_rebase_head(repository).await else {
        return Ok(RebaseResult::Aborted);
    };
    let has_tracked_changes = status.working_directory.files().iter().any(is_tracked);
    let action = if has_tracked_changes {
        "--continue"
    } else {
        log::warn!(
            "[rebase] no tracked changes to commit for {rebase_head}, continuing rebase but skipping this commit"
        );
        "--skip"
    };
    let command = GitCommand::new("continueRebase", &repository.path)
        .args(["rebase", action])
        .env("GIT_EDITOR", NO_OP_EDITOR)
        .expected_errors(&[
            GitErrorKind::RebaseConflicts,
            GitErrorKind::UnresolvedConflicts,
        ]);
    let command = match progress {
        Some(callback) => {
            let Some(snapshot) = get_rebase_snapshot(git, repository).await? else {
                log::warn!(
                    "[continueRebase] unable to get rebase status, skipping any other steps"
                );
                return Ok(RebaseResult::Aborted);
            };
            with_progress(command, snapshot.commits, callback)
        }
        None => command,
    };
    let output = git.run(command).await?;
    parse_rebase_result(&output)
}

#[cfg(test)]
mod tests {
    use super::is_up_to_date_message;

    #[test]
    fn recognises_a_branch_that_is_already_up_to_date() {
        assert!(is_up_to_date_message(
            "Current branch feature is up to date.\n"
        ));
        assert!(is_up_to_date_message("current branch main is up to date."));
        assert!(!is_up_to_date_message("Current branch is up to date."));
        assert!(!is_up_to_date_message(
            "Successfully rebased and updated refs/heads/feature."
        ));
    }
}
