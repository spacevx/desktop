use std::collections::BTreeMap;

use desktop_models::{ManualConflictResolution, Repository, WorkingDirectoryFileChange};

use crate::{
    Git, GitCommand, GitError, GitOutput, HookCallbacks, OutputListener, reset::unstage_all,
    run_with_hooks, stage::stage_manual_conflict_resolution, update_index::stage_files,
};

const COMMIT_HOOKS: [&str; 5] = [
    "pre-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-auto-gc",
];
const AMEND_HOOK: &str = "post-rewrite";

pub struct CommitRequest<'a> {
    pub message: &'a str,
    pub files: &'a [WorkingDirectoryFileChange],
    pub flags: &'a [CommitFlag],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommitFlag {
    Amend,
    NoVerify,
    SignOff,
    AllowEmpty,
}

impl CommitFlag {
    const ARGUMENT_ORDER: [Self; 4] =
        [Self::Amend, Self::NoVerify, Self::SignOff, Self::AllowEmpty];

    const fn argument(self) -> &'static str {
        match self {
            Self::Amend => "--amend",
            Self::NoVerify => "--no-verify",
            Self::SignOff => "--signoff",
            Self::AllowEmpty => "--allow-empty",
        }
    }
}

fn parse_commit_sha(name: &'static str, output: &GitOutput) -> Result<String, GitError> {
    let stdout = output.stdout_text();
    stdout
        .split(']')
        .next()
        .and_then(|header| header.split(' ').nth(1))
        .map(str::to_owned)
        .ok_or_else(|| GitError::unexpected(name, "the commit summary does not name a commit"))
}

pub async fn create_commit(
    git: &Git,
    repository: &Repository,
    message: &str,
    files: &[WorkingDirectoryFileChange],
    flags: &[CommitFlag],
) -> Result<String, GitError> {
    let request = CommitRequest {
        message,
        files,
        flags,
    };
    create_commit_with_hooks(git, repository, &request, &HookCallbacks::default(), None).await
}

pub async fn create_commit_with_hooks(
    git: &Git,
    repository: &Repository,
    request: &CommitRequest<'_>,
    hooks: &HookCallbacks,
    on_output: Option<OutputListener>,
) -> Result<String, GitError> {
    unstage_all(git, repository).await?;
    stage_files(git, repository, request.files).await?;

    let arguments = CommitFlag::ARGUMENT_ORDER
        .into_iter()
        .filter(|flag| request.flags.contains(flag))
        .map(CommitFlag::argument);
    let mut command = GitCommand::new("createCommit", &repository.path)
        .args(["commit", "-F", "-"])
        .args(arguments)
        .stdin(request.message);
    command.on_output = on_output;
    let mut intercepted = COMMIT_HOOKS.to_vec();
    if request.flags.contains(&CommitFlag::Amend) {
        intercepted.push(AMEND_HOOK);
    }
    let output = run_with_hooks(git, command, &intercepted, hooks).await?;
    parse_commit_sha("createCommit", &output)
}

pub async fn create_merge_commit(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    manual_resolutions: &BTreeMap<String, ManualConflictResolution>,
) -> Result<String, GitError> {
    for (path, resolution) in manual_resolutions {
        if let Some(file) = files.iter().find(|file| &file.path == path) {
            stage_manual_conflict_resolution(git, repository, file, *resolution).await?;
        } else {
            log::error!("couldn't find file {path} even though there's a manual resolution for it");
        }
    }

    let other_files = files
        .iter()
        .filter(|file| !manual_resolutions.contains_key(&file.path));
    stage_files(git, repository, other_files).await?;

    let command = GitCommand::new("createMergeCommit", &repository.path).args([
        "commit",
        "--no-edit",
        "--cleanup=strip",
    ]);
    let output = git.run(command).await?;
    parse_commit_sha("createMergeCommit", &output)
}

#[cfg(test)]
mod merge_tests;
#[cfg(test)]
mod partial_tests;
#[cfg(test)]
mod tests;
