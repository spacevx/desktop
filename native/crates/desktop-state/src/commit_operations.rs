use desktop_git::{
    CheckoutOptions, Git, GitError, GitResetMode, UntrackedFiles, checkout_commit, checkout_paths,
    delete_ref, get_status, reset, revert_commit, unstage_all_files,
};
use desktop_models::{AppFileStatusKind, Commit, CommitOneLine, Remote, Repository};

use crate::{CommitMessage, ProgressSender, StateError};

const HEAD: &str = "HEAD";
const UNDO_FIRST_COMMIT_REASON: &str = "Reverting first commit";
const TOO_MANY_FILES: &str = "Unable to undo commit because there are too many files in your repository's working directory.";

pub fn restored_commit_message(commit: &Commit) -> CommitMessage {
    CommitMessage {
        summary: commit.summary.clone(),
        description: commit.body.trim_end_matches(['\r', '\n']).to_owned(),
    }
}

async fn undo_first_commit(git: &Git, repository: &Repository) -> Result<(), StateError> {
    let status = get_status(git, repository, UntrackedFiles::All)
        .await?
        .ok_or_else(|| StateError::Message(TOO_MANY_FILES.to_owned()))?;
    let deleted: Vec<&str> = status
        .working_directory
        .files()
        .iter()
        .filter(|file| file.kind() == AppFileStatusKind::Deleted)
        .map(|file| file.path.as_str())
        .collect();
    if !deleted.is_empty() {
        checkout_paths(git, repository, &deleted).await?;
    }
    delete_ref(git, repository, HEAD, Some(UNDO_FIRST_COMMIT_REASON)).await?;
    unstage_all_files(git, repository).await?;
    Ok(())
}

pub async fn undo_commit(
    git: &Git,
    repository: &Repository,
    commit: &Commit,
) -> Result<(), StateError> {
    match commit.parent_shas.first() {
        None => undo_first_commit(git, repository).await,
        Some(parent) => {
            reset(git, repository, GitResetMode::Mixed, parent.as_str()).await?;
            Ok(())
        }
    }
}

pub async fn reset_to_commit(
    git: &Git,
    repository: &Repository,
    commit: &Commit,
) -> Result<(), GitError> {
    reset(git, repository, GitResetMode::Mixed, commit.sha.as_str()).await
}

pub async fn revert_commit_changes(
    git: &Git,
    repository: &Repository,
    commit: &Commit,
    current_remote: Option<&Remote>,
) -> Result<(), GitError> {
    revert_commit(git, repository, commit, current_remote).await
}

pub async fn checkout_detached_commit(
    git: &Git,
    repository: &Repository,
    commit: &CommitOneLine,
    current_remote: Option<&Remote>,
    sender: ProgressSender,
) -> Result<(), GitError> {
    let options = CheckoutOptions::default().on_progress(move |progress| {
        sender.try_send(progress.step).ok();
    });
    let options = match current_remote {
        Some(remote) => options.with_current_remote(remote),
        None => options,
    };
    checkout_commit(git, repository, commit, options).await
}

#[cfg(test)]
mod tests;
