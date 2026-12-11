use async_channel::Sender;
use desktop_git::{
    CheckoutOptions, CherryPickProgressCallback, CherryPickResult, Git, GitError, GitResetMode,
    UntrackedFiles, abort_cherry_pick, checkout_branch, cherry_pick, continue_cherry_pick,
    get_cherry_pick_snapshot, get_status, is_cherry_pick_head_found, reset,
};
use desktop_models::{
    Branch, CommitOneLine, MultiCommitOperationProgress, Remote, Repository,
    WorkingDirectoryFileChange,
};

use crate::{
    BranchCreation, BranchDeletion, CherryPickTargetOrigin, CherryPickUndo, ManualResolutions,
    StateError, UpstreamDeletion, create_branch_from, delete_branch,
};

pub type CherryPickProgressSender = Sender<MultiCommitOperationProgress>;

#[derive(Clone, Debug)]
pub struct CherryPickRun {
    pub target_branch: Branch,
    pub commits: Vec<CommitOneLine>,
    pub current_remote: Option<Remote>,
}

#[derive(Debug)]
pub enum CherryPickOutcome {
    LocalChanges(Vec<String>),
    CheckoutFailed(Option<GitError>),
    Picked {
        target_branch_name: String,
        result: Result<CherryPickResult, GitError>,
    },
}

#[derive(Debug)]
pub enum CherryPickBranchOutcome {
    LocalChanges(Vec<String>),
    Created(Branch),
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CherryPickUndoOutcome {
    CommitsRemoved,
    BranchDeleted,
}

fn progress_callback(sender: CherryPickProgressSender) -> CherryPickProgressCallback {
    Box::new(move |progress| {
        sender.try_send(progress).ok();
    })
}

fn checkout_options(remote: Option<&Remote>) -> CheckoutOptions<'_> {
    match remote {
        Some(remote) => CheckoutOptions::default().with_current_remote(remote),
        None => CheckoutOptions::default(),
    }
}

pub async fn uncommitted_paths(
    git: &Git,
    repository: &Repository,
) -> Result<Vec<String>, GitError> {
    let status = get_status(git, repository, UntrackedFiles::All).await?;
    Ok(status.map_or_else(Vec::new, |status| {
        status
            .working_directory
            .files()
            .iter()
            .map(|file| file.path.clone())
            .collect()
    }))
}

pub async fn create_branch_for_cherry_pick(
    git: &Git,
    repository: &Repository,
    creation: &BranchCreation,
) -> Result<CherryPickBranchOutcome, StateError> {
    let paths = uncommitted_paths(git, repository).await?;
    if !paths.is_empty() {
        return Ok(CherryPickBranchOutcome::LocalChanges(paths));
    }
    Ok(create_branch_from(git, repository, creation).await?.map_or(
        CherryPickBranchOutcome::Missing,
        CherryPickBranchOutcome::Created,
    ))
}

async fn checkout_returning_name(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    remote: Option<&Remote>,
) -> Result<Option<String>, GitError> {
    checkout_branch(git, repository, branch, checkout_options(remote)).await?;
    let status = get_status(git, repository, UntrackedFiles::All).await?;
    Ok(status.and_then(|status| status.current_branch))
}

pub async fn checkout_and_cherry_pick(
    git: &Git,
    repository: &Repository,
    run: CherryPickRun,
    progress: CherryPickProgressSender,
) -> CherryPickOutcome {
    match uncommitted_paths(git, repository).await {
        Ok(paths) if !paths.is_empty() => return CherryPickOutcome::LocalChanges(paths),
        Ok(_) => {}
        Err(error) => return CherryPickOutcome::CheckoutFailed(Some(error)),
    }
    let remote = run.current_remote.as_ref();
    let name = match checkout_returning_name(git, repository, &run.target_branch, remote).await {
        Ok(Some(name)) => name,
        Ok(None) => return CherryPickOutcome::CheckoutFailed(None),
        Err(error) => return CherryPickOutcome::CheckoutFailed(Some(error)),
    };
    let callback = progress_callback(progress);
    let result = cherry_pick(git, repository, &run.commits, Some(callback)).await;
    CherryPickOutcome::Picked {
        target_branch_name: name,
        result,
    }
}

pub async fn continue_cherry_pick_with_progress(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    resolutions: &ManualResolutions,
    progress: CherryPickProgressSender,
) -> Result<CherryPickResult, GitError> {
    if let Some(snapshot) = get_cherry_pick_snapshot(git, repository).await? {
        progress.try_send(snapshot.progress).ok();
    }
    let callback = progress_callback(progress);
    continue_cherry_pick(git, repository, files, resolutions, Some(callback)).await
}

async fn checkout_if_some(
    git: &Git,
    repository: &Repository,
    branch: Option<&Branch>,
    remote: Option<&Remote>,
) -> Result<(), GitError> {
    match branch {
        Some(branch) => checkout_branch(git, repository, branch, checkout_options(remote)).await,
        None => Ok(()),
    }
}

pub async fn abort_cherry_pick_and_return(
    git: &Git,
    repository: &Repository,
    source_branch: Option<&Branch>,
    remote: Option<&Remote>,
) -> Result<(), GitError> {
    let aborted = abort_cherry_pick(git, repository).await;
    let returned = checkout_if_some(git, repository, source_branch, remote).await;
    aborted.and(returned)
}

pub async fn clear_cherry_picking_head(
    git: &Git,
    repository: &Repository,
    source_branch: Option<&Branch>,
    remote: Option<&Remote>,
) -> Result<(), GitError> {
    if !is_cherry_pick_head_found(repository).await {
        return Ok(());
    }
    abort_cherry_pick_and_return(git, repository, source_branch, remote).await
}

pub struct CherryPickUndoRequest {
    pub undo: CherryPickUndo,
    pub target_branch: Branch,
    pub checkout_after_delete: Option<Branch>,
    pub current_remote: Option<Remote>,
    pub remotes: Vec<Remote>,
}

pub async fn undo_cherry_pick(
    git: &Git,
    repository: &Repository,
    request: CherryPickUndoRequest,
) -> Result<CherryPickUndoOutcome, StateError> {
    let remote = request.current_remote.as_ref();
    match request.undo.target_origin {
        CherryPickTargetOrigin::Created => {
            let deletion = BranchDeletion {
                branch: request.target_branch,
                upstream: UpstreamDeletion::Keep,
                checkout_first: request.checkout_after_delete,
                current_remote: request.current_remote,
                remotes: request.remotes,
            };
            delete_branch(git, repository, &deletion).await?;
            Ok(CherryPickUndoOutcome::BranchDeleted)
        }
        CherryPickTargetOrigin::Existing => {
            let undo_sha = request.undo.undo_sha.as_str();
            reset(git, repository, GitResetMode::Hard, undo_sha).await?;
            let source = request.undo.source_branch.as_ref();
            checkout_if_some(git, repository, source, remote).await?;
            Ok(CherryPickUndoOutcome::CommitsRemoved)
        }
    }
}

#[cfg(test)]
mod tests;
