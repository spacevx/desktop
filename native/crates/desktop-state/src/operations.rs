use std::path::Path;

use async_channel::Sender;
use desktop_git::{
    CheckoutOptions, CommitFlag, ForcePush, Git, GitError, HookCallbacks, PullOptions, PushOptions,
    PushTarget, TaskOrigin, WhitespaceChanges, checkout_branch, clone, create_commit, fetch,
    format_commit_message, get_working_directory_diff, pull, push,
};
use desktop_models::{
    Branch, BranchName, CloneOptions, CloneProgress, CommitContext, Diff, ProgressStep, Remote,
    Repository, WorkingDirectoryFileChange,
};

use crate::{StateError, Tip};

const UNBORN_BRANCH: &str = "The current branch is unborn.";
const DETACHED_HEAD: &str = "The current repository is in a detached HEAD state.";
const UNKNOWN_BRANCH: &str = "The current branch could not be determined.";
const NO_TRACKING_BRANCH: &str = "The current branch does not track a remote branch.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NetworkOperation {
    Fetch,
    Pull,
    Push,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkRequest {
    pub operation: NetworkOperation,
    pub remote: Remote,
    pub tip: Tip,
    pub hooks: HookCallbacks,
    pub tags: Vec<String>,
    pub force: ForcePush,
}

pub type ProgressSender = Sender<ProgressStep>;

fn report(sender: &ProgressSender, step: ProgressStep) {
    sender.try_send(step).ok();
}

fn current_branch(tip: &Tip) -> Result<&Branch, StateError> {
    let reason = match tip {
        Tip::Valid(branch) => return Ok(branch),
        Tip::Unborn { .. } => UNBORN_BRANCH,
        Tip::Detached { .. } => DETACHED_HEAD,
        Tip::Unknown => UNKNOWN_BRANCH,
    };
    Err(StateError::Message(reason.to_owned()))
}

pub async fn commit_changes(
    git: &Git,
    repository: &Repository,
    context: &CommitContext,
    files: &[WorkingDirectoryFileChange],
) -> Result<String, GitError> {
    let message = format_commit_message(git, repository, context).await?;
    create_commit(git, repository, &message, files, commit_flags(context)).await
}

pub(crate) const fn commit_flags(context: &CommitContext) -> &'static [CommitFlag] {
    if context.is_amend {
        &[CommitFlag::Amend]
    } else {
        &[]
    }
}

pub async fn load_working_directory_diff(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Result<Diff, GitError> {
    get_working_directory_diff(git, repository, file, WhitespaceChanges::Shown).await
}

async fn push_current_branch(
    git: &Git,
    repository: &Repository,
    request: &NetworkRequest,
    sender: ProgressSender,
) -> Result<(), StateError> {
    let branch = current_branch(&request.tip)?;
    let remote_branch = branch
        .upstream_without_remote()
        .and_then(|name| BranchName::new(name).ok());
    let target = PushTarget {
        remote: &request.remote,
        local_branch: &branch.name,
        remote_branch: remote_branch.as_ref(),
        tags: &request.tags,
    };
    let progress = Box::new(move |progress: desktop_models::PushProgress| {
        report(&sender, progress.step);
    });
    push(
        git,
        repository,
        &target,
        &PushOptions {
            hooks: request.hooks.clone(),
            force: request.force,
            ..PushOptions::default()
        },
        Some(progress),
    )
    .await?;
    Ok(())
}

async fn pull_current_branch(
    git: &Git,
    repository: &Repository,
    request: &NetworkRequest,
    sender: ProgressSender,
) -> Result<(), StateError> {
    if current_branch(&request.tip)?.upstream.is_none() {
        return Err(StateError::Message(NO_TRACKING_BRANCH.to_owned()));
    }
    let options = PullOptions {
        progress: Some(Box::new(move |progress| report(&sender, progress.step))),
        ..PullOptions::default()
    };
    pull(git, repository, &request.remote, options).await?;
    Ok(())
}

pub async fn run_network_operation(
    git: &Git,
    repository: &Repository,
    request: &NetworkRequest,
    sender: ProgressSender,
) -> Result<(), StateError> {
    match request.operation {
        NetworkOperation::Fetch => {
            let progress = Box::new(move |progress: desktop_models::FetchProgress| {
                report(&sender, progress.step);
            });
            let origin = TaskOrigin::UserInitiated;
            fetch(git, repository, &request.remote, Some(progress), origin).await?;
            Ok(())
        }
        NetworkOperation::Pull => pull_current_branch(git, repository, request, sender).await,
        NetworkOperation::Push => push_current_branch(git, repository, request, sender).await,
    }
}

pub async fn switch_branch(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    current_remote: Option<&Remote>,
    sender: ProgressSender,
) -> Result<(), GitError> {
    let options =
        CheckoutOptions::default().on_progress(move |progress| report(&sender, progress.step));
    let options = match current_remote {
        Some(remote) => options.with_current_remote(remote),
        None => options,
    };
    checkout_branch(git, repository, branch, options).await
}

pub async fn clone_repository(
    git: &Git,
    url: &str,
    path: &Path,
    options: &CloneOptions,
    sender: ProgressSender,
) -> Result<(), GitError> {
    let progress = Box::new(move |progress: CloneProgress| report(&sender, progress.step));
    clone(git, url, path, options, Some(progress)).await
}

#[cfg(test)]
mod tests;
