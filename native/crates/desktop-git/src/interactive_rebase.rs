mod snapshot;
mod todo_file;

use std::collections::BTreeMap;

use desktop_models::{
    AppFileStatusKind, CommitOneLine, ManualConflictResolution, Repository,
    WorkingDirectoryFileChange,
};

use self::{snapshot::rebase_snapshot_commits, todo_file::TemporaryFile};
use crate::{
    Git, GitCommand, GitError, GitErrorKind, GitOutput, RebaseProgressCallback, UntrackedFiles,
    get_status, git_dir, rebase::RebaseProgressParser, stage_files,
    stage_manual_conflict_resolution,
};

const NO_OP_EDITOR: &str = ":";
const EDITOR_VARIABLE: &str = "GIT_EDITOR";
const SEQUENCE_EDITOR_VARIABLE: &str = "GIT_SEQUENCE_EDITOR";
const ROOT_ARGUMENT: &str = "--root";
const REBASE_HEAD: &str = "REBASE_HEAD";
const UP_TO_DATE_PREFIX: &str = "Current branch ";
const UP_TO_DATE_SUFFIX: &str = " is up to date.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InteractiveRebaseResult {
    CompletedWithoutError,
    AlreadyUpToDate,
    ConflictsEncountered,
    OutstandingFilesNotStaged,
    Aborted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InteractiveRebaseAction {
    Squash,
    Reorder,
}

impl InteractiveRebaseAction {
    const fn command_name(self) -> &'static str {
        match self {
            Self::Squash => "Squash",
            Self::Reorder => "Reorder",
        }
    }
}

pub struct InteractiveRebaseOptions {
    pub action: InteractiveRebaseAction,
    pub commit_message: Option<String>,
    pub commits: Vec<CommitOneLine>,
    pub progress: Option<RebaseProgressCallback>,
}

fn is_up_to_date(stdout: &str) -> bool {
    let trimmed = stdout.trim();
    trimmed.len() > UP_TO_DATE_PREFIX.len() + UP_TO_DATE_SUFFIX.len()
        && trimmed.starts_with(UP_TO_DATE_PREFIX)
        && trimmed.ends_with(UP_TO_DATE_SUFFIX)
        && !trimmed
            .trim_start_matches(UP_TO_DATE_PREFIX)
            .trim_end_matches(UP_TO_DATE_SUFFIX)
            .contains(' ')
}

pub(crate) fn parse_rebase_result(
    name: &'static str,
    output: &GitOutput,
) -> Result<InteractiveRebaseResult, GitError> {
    if output.exit_code == 0 {
        if is_up_to_date(&output.stdout_text()) {
            return Ok(InteractiveRebaseResult::AlreadyUpToDate);
        }
        return Ok(InteractiveRebaseResult::CompletedWithoutError);
    }
    match output.error {
        Some(GitErrorKind::RebaseConflicts) => Ok(InteractiveRebaseResult::ConflictsEncountered),
        Some(GitErrorKind::UnresolvedConflicts) => {
            Ok(InteractiveRebaseResult::OutstandingFilesNotStaged)
        }
        Some(_) | None => Err(GitError::UnexpectedOutput {
            name,
            detail: output.stderr_text().into_owned(),
        }),
    }
}

fn with_progress(
    command: GitCommand,
    commits: Vec<CommitOneLine>,
    progress: Option<RebaseProgressCallback>,
) -> GitCommand {
    let Some(mut progress) = progress else {
        return command;
    };
    let parser = RebaseProgressParser::new(commits);
    command.on_stderr_line(move |line| {
        if let Some(update) = parser.parse(line) {
            progress(update);
        }
    })
}

fn sequence_editor(todo: &TemporaryFile) -> String {
    format!("sequence.editor=cat \"{}\" >", todo.shell_path())
}

pub async fn rebase_interactive(
    git: &Git,
    repository: &Repository,
    todo: &str,
    last_retained_commit_ref: Option<&str>,
    options: InteractiveRebaseOptions,
) -> Result<InteractiveRebaseResult, GitError> {
    let todo_file = TemporaryFile::create("rebaseTodo", todo).await?;
    let message_file = match options
        .commit_message
        .as_deref()
        .filter(|message| !message.trim().is_empty())
    {
        Some(message) => Some(TemporaryFile::create("rebaseCommitMessage", message).await?),
        None => None,
    };
    let editor = message_file.as_ref().map_or_else(
        || NO_OP_EDITOR.to_owned(),
        |file| format!("cat \"{}\" >", file.shell_path()),
    );
    let reference = last_retained_commit_ref.unwrap_or(ROOT_ARGUMENT);
    let command = GitCommand::new(options.action.command_name(), &repository.path)
        .args(["-c", sequence_editor(&todo_file).as_str(), "rebase", "-i"])
        .arg(reference)
        .env_remove(SEQUENCE_EDITOR_VARIABLE)
        .env(EDITOR_VARIABLE, editor)
        .expected_errors(&[GitErrorKind::RebaseConflicts]);
    let command = with_progress(command, options.commits, options.progress);
    let output = git.run(command).await?;
    drop(todo_file);
    drop(message_file);
    parse_rebase_result(options.action.command_name(), &output)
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
                "[continueRebase] couldn't find file {path} even though there's a manual resolution for it"
            ),
        }
    }
    let other_files = files.iter().filter(|file| {
        file.status.kind() != AppFileStatusKind::Untracked
            && !manual_resolutions.contains_key(&file.path)
    });
    stage_files(git, repository, other_files).await
}

pub async fn continue_interactive_rebase(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    manual_resolutions: &BTreeMap<String, ManualConflictResolution>,
    progress: Option<RebaseProgressCallback>,
) -> Result<InteractiveRebaseResult, GitError> {
    stage_for_continue(git, repository, files, manual_resolutions).await?;
    let Some(status) = get_status(git, repository, UntrackedFiles::All).await? else {
        log::warn!("[continueRebase] unable to get status after staging changes");
        return Ok(InteractiveRebaseResult::Aborted);
    };
    if !git_dir::contains(repository, REBASE_HEAD).await {
        log::warn!("[continueRebase] .git/REBASE_HEAD is missing, it is unsafe to continue");
        return Ok(InteractiveRebaseResult::Aborted);
    }
    let has_tracked_files = status
        .working_directory
        .files()
        .iter()
        .any(|file| file.status.kind() != AppFileStatusKind::Untracked);
    let (name, argument) = if has_tracked_files {
        ("continueRebase", "--continue")
    } else {
        ("continueRebaseSkipCurrentCommit", "--skip")
    };
    let commits = rebase_snapshot_commits(git, repository).await;
    let command = GitCommand::new(name, &repository.path)
        .args(["rebase", argument])
        .env(EDITOR_VARIABLE, NO_OP_EDITOR)
        .expected_errors(&[
            GitErrorKind::RebaseConflicts,
            GitErrorKind::UnresolvedConflicts,
        ]);
    let command = with_progress(command, commits, progress);
    let output = git.run(command).await?;
    parse_rebase_result(name, &output)
}

pub async fn abort_interactive_rebase(git: &Git, repository: &Repository) -> Result<(), GitError> {
    let command = GitCommand::new("abortRebase", &repository.path).args(["rebase", "--abort"]);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
