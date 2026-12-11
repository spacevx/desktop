use desktop_git::{
    ChangedFile, ChangesetData, Git, GitError, LogOptions, WhitespaceChanges, get_changed_files,
    get_commit_diff, get_commit_range_changed_files, get_commit_range_diff, get_commits, rev_range,
};
use desktop_models::{Branch, Commit, CommitSha, CommittedFileChange, Diff, Repository};

use super::COMMIT_BATCH_SIZE;
use crate::Tip;

const HEAD: &str = "HEAD";
const NOT_REMOTES: [&str; 2] = ["--not", "--remotes"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryBatch {
    pub tip: Option<CommitSha>,
    pub commits: Option<Vec<Commit>>,
    pub local_commits: Vec<Commit>,
}

#[derive(Clone, Copy, Debug)]
pub struct LocalHistory<'a> {
    pub branch: &'a Branch,
    pub known: &'a [CommitSha],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextBatch {
    Local(Vec<Commit>),
    Head(Vec<Commit>),
}

pub async fn load_commit_batch(
    git: &Git,
    repository: &Repository,
    skip: usize,
) -> Result<Vec<Commit>, GitError> {
    let options = LogOptions {
        revision_range: Some(HEAD),
        limit: Some(COMMIT_BATCH_SIZE),
        skip: Some(skip),
        ..LogOptions::default()
    };
    get_commits(git, repository, options).await
}

pub async fn load_local_commits(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    skip: Option<usize>,
) -> Result<Vec<Commit>, GitError> {
    let range = branch
        .upstream
        .as_ref()
        .map(|upstream| rev_range(upstream.as_str(), branch.name.as_str()));
    let additional_arguments: &[&str] = if range.is_some() { &[] } else { &NOT_REMOTES };
    let options = LogOptions {
        revision_range: Some(range.as_deref().unwrap_or(HEAD)),
        limit: Some(COMMIT_BATCH_SIZE),
        skip,
        additional_arguments,
    };
    get_commits(git, repository, options).await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryReload {
    Commits,
    LocalCommitsOnly,
}

pub const fn tip_sha(tip: &Tip) -> Option<&CommitSha> {
    match tip {
        Tip::Valid(branch) => Some(&branch.tip),
        Tip::Detached { sha } => Some(sha),
        Tip::Unknown | Tip::Unborn { .. } => None,
    }
}

pub async fn load_history(
    git: &Git,
    repository: &Repository,
    tip: &Tip,
    reload: HistoryReload,
) -> Result<HistoryBatch, GitError> {
    let sha = tip_sha(tip).cloned();
    let local_commits = match tip.branch() {
        Some(branch) => load_local_commits(git, repository, branch, None).await?,
        None => Vec::new(),
    };
    let commits = match reload {
        HistoryReload::Commits => Some(load_commit_batch(git, repository, 0).await?),
        HistoryReload::LocalCommitsOnly => None,
    };
    Ok(HistoryBatch {
        tip: sha,
        commits,
        local_commits,
    })
}

pub async fn load_next_batch(
    git: &Git,
    repository: &Repository,
    local: Option<LocalHistory<'_>>,
    loaded: usize,
) -> Result<NextBatch, GitError> {
    if let Some(LocalHistory { branch, known }) = local {
        let fresh: Vec<Commit> = load_local_commits(git, repository, branch, Some(loaded))
            .await?
            .into_iter()
            .filter(|commit| !known.contains(&commit.sha))
            .collect();
        if !fresh.is_empty() {
            return Ok(NextBatch::Local(fresh));
        }
    }
    load_commit_batch(git, repository, loaded)
        .await
        .map(NextBatch::Head)
}

pub async fn load_commit_changeset(
    git: &Git,
    repository: &Repository,
    ordered: &[CommitSha],
) -> Result<ChangesetData, GitError> {
    let shas: Vec<&str> = ordered.iter().map(CommitSha::as_str).collect();
    match shas.as_slice() {
        [] => Ok(ChangesetData::default()),
        [sha] => get_changed_files(git, repository, sha).await,
        [_, _, ..] => get_commit_range_changed_files(git, repository, &shas).await,
    }
}

pub async fn load_commit_file_diff(
    git: &Git,
    repository: &Repository,
    file: &CommittedFileChange,
    ordered: &[CommitSha],
) -> Result<Diff, GitError> {
    let changed = ChangedFile::from(file);
    let shas: Vec<&str> = ordered.iter().map(CommitSha::as_str).collect();
    match shas.as_slice() {
        [sha] => get_commit_diff(git, repository, changed, sha, WhitespaceChanges::Shown).await,
        [] | [_, _, ..] => {
            get_commit_range_diff(git, repository, changed, &shas, WhitespaceChanges::Shown).await
        }
    }
}

#[cfg(test)]
mod tests;
