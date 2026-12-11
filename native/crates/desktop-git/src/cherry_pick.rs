mod progress;
mod snapshot;

use std::collections::BTreeMap;

use desktop_models::{
    AppFileStatusKind, CommitOneLine, ManualConflictResolution, Repository,
    WorkingDirectoryFileChange,
};

pub use self::progress::CherryPickProgressCallback;
use self::progress::with_progress;
pub use self::snapshot::{CherryPickSnapshot, get_cherry_pick_snapshot};
use crate::{
    Git, GitCommand, GitError, GitErrorKind, GitOutput, git_dir,
    stage::stage_manual_conflict_resolution,
    status::{UntrackedFiles, get_status},
    update_index::stage_files,
};

pub(crate) const CHERRY_PICK_HEAD: &str = "CHERRY_PICK_HEAD";
const MAINLINE_PARENT: &str = "1";
const EDITOR_VARIABLE: &str = "GIT_EDITOR";
const NO_EDITOR: &str = ":";
const CONFLICT_ERRORS: [GitErrorKind; 2] = [
    GitErrorKind::MergeConflicts,
    GitErrorKind::ConflictModifyDeletedInBranch,
];
const CONTINUE_ERRORS: [GitErrorKind; 3] = [
    GitErrorKind::MergeConflicts,
    GitErrorKind::ConflictModifyDeletedInBranch,
    GitErrorKind::UnresolvedConflicts,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CherryPickResult {
    CompletedWithoutError,
    ConflictsEncountered,
    OutstandingFilesNotStaged,
    UnableToStart,
}

fn parse_result(name: &'static str, output: &GitOutput) -> Result<CherryPickResult, GitError> {
    if output.exit_code == 0 {
        return Ok(CherryPickResult::CompletedWithoutError);
    }
    match output.error {
        Some(GitErrorKind::MergeConflicts | GitErrorKind::ConflictModifyDeletedInBranch) => {
            Ok(CherryPickResult::ConflictsEncountered)
        }
        Some(GitErrorKind::UnresolvedConflicts) => Ok(CherryPickResult::OutstandingFilesNotStaged),
        Some(_) | None => Err(GitError::unexpected(
            name,
            format!("unhandled cherry-pick result: {}", output.stderr_text()),
        )),
    }
}

pub async fn is_cherry_pick_head_found(repository: &Repository) -> bool {
    git_dir::contains(repository, CHERRY_PICK_HEAD).await
}

pub async fn cherry_pick(
    git: &Git,
    repository: &Repository,
    commits: &[CommitOneLine],
    progress: Option<CherryPickProgressCallback>,
) -> Result<CherryPickResult, GitError> {
    if commits.is_empty() {
        return Ok(CherryPickResult::UnableToStart);
    }
    let command = GitCommand::new("cherry-pick", &repository.path)
        .arg("cherry-pick")
        .args(commits.iter().map(|commit| commit.sha.as_str()))
        .args(["--empty=keep", "-m", MAINLINE_PARENT])
        .expected_errors(&CONFLICT_ERRORS);
    let command = with_progress(command, commits.to_vec(), 0, progress);
    let output = git.run(command).await?;
    parse_result("cherry-pick", &output)
}

async fn stage_for_continue(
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
                "couldn't find file {path} even though there's a manual resolution for it"
            ),
        }
    }
    let other_files = files.iter().filter(|file| {
        file.status.kind() != AppFileStatusKind::Untracked
            && !manual_resolutions.contains_key(&file.path)
    });
    stage_files(git, repository, other_files).await
}

pub async fn continue_cherry_pick(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    manual_resolutions: &BTreeMap<String, ManualConflictResolution>,
    progress: Option<CherryPickProgressCallback>,
) -> Result<CherryPickResult, GitError> {
    stage_for_continue(git, repository, files, manual_resolutions).await?;
    let Some(status) = get_status(git, repository, UntrackedFiles::All).await? else {
        log::warn!("unable to get status after staging changes, skipping any other steps");
        return Ok(CherryPickResult::UnableToStart);
    };
    if !is_cherry_pick_head_found(repository).await {
        return Ok(CherryPickResult::UnableToStart);
    }
    let (commits, count) = if progress.is_some() {
        let Some(snapshot) = get_cherry_pick_snapshot(git, repository).await? else {
            log::warn!("unable to get cherry-pick status, skipping other steps");
            return Ok(CherryPickResult::UnableToStart);
        };
        (snapshot.commits, snapshot.cherry_picked_count)
    } else {
        (Vec::new(), 0)
    };
    let has_tracked_changes = status
        .working_directory
        .files()
        .iter()
        .any(|file| file.status.kind() != AppFileStatusKind::Untracked);
    let (name, arguments): (&'static str, [&str; 2]) = if has_tracked_changes {
        ("continueCherryPick", ["cherry-pick", "--continue"])
    } else {
        log::warn!("no tracked changes to commit, continuing cherry-pick but skipping this commit");
        (
            "continueCherryPickSkipCurrentCommit",
            ["commit", "--allow-empty"],
        )
    };
    let command = GitCommand::new(name, &repository.path)
        .args(arguments)
        .env(EDITOR_VARIABLE, NO_EDITOR)
        .expected_errors(&CONTINUE_ERRORS);
    let command = with_progress(command, commits, count, progress);
    let output = git.run(command).await?;
    parse_result(name, &output)
}

pub async fn abort_cherry_pick(git: &Git, repository: &Repository) -> Result<(), GitError> {
    let command =
        GitCommand::new("abortCherryPick", &repository.path).args(["cherry-pick", "--abort"]);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod conflict_tests;
#[cfg(test)]
mod tests;
