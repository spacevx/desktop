use std::{collections::HashSet, time::SystemTime};

use desktop_git::{
    Git, GitError, UntrackedFiles, get_author_identity, get_branches, get_default_branch,
    get_remote_head, get_remotes, get_status,
};
use desktop_models::{
    Branch, BranchKind, BranchName, CommitIdentity, Remote, RemoteName, Repository, StatusResult,
};

use crate::{Tip, recent_branches::load_recent_branches};

const DEFAULT_REMOTE_NAME: &str = "origin";
const UPSTREAM_REMOTE_NAME: &str = "upstream";
const FETCH_HEAD: &str = "FETCH_HEAD";

#[derive(Clone, Debug, PartialEq)]
pub struct RepositorySnapshot {
    pub status: Option<StatusResult>,
    pub tip: Tip,
    pub branches: Vec<Branch>,
    pub default_branch: Option<Branch>,
    pub recent_branches: Vec<Branch>,
    pub remotes: Vec<Remote>,
    pub current_remote: Option<Remote>,
    pub last_fetched: Option<SystemTime>,
    pub commit_author: Option<CommitIdentity>,
}

pub fn find_default_remote(remotes: &[Remote]) -> Option<&Remote> {
    remotes
        .iter()
        .find(|remote| remote.name.as_str() == DEFAULT_REMOTE_NAME)
        .or_else(|| remotes.first())
}

pub(crate) fn merge_remote_and_local_branches(branches: Vec<Branch>) -> Vec<Branch> {
    let (local, remote): (Vec<Branch>, Vec<Branch>) = branches
        .into_iter()
        .partition(|branch| branch.kind == BranchKind::Local);
    let tracked: HashSet<BranchName> = local
        .iter()
        .filter_map(|branch| branch.upstream.clone())
        .collect();
    let untracked_remote = remote
        .into_iter()
        .filter(|branch| !tracked.contains(&branch.name));
    local.into_iter().chain(untracked_remote).collect()
}

pub(crate) fn pick_default_branch<'a>(
    branches: &'a [Branch],
    default_name: &str,
    remote_ref: Option<&str>,
) -> Option<&'a Branch> {
    let mut local_hit = None;
    let mut local_tracking_hit: Option<&Branch> = None;
    let mut remote_hit = None;
    for branch in branches {
        let is_default_name = branch.name.as_str() == default_name;
        match branch.kind {
            BranchKind::Local => {
                if is_default_name {
                    local_hit = Some(branch);
                }
                let upstream = branch.upstream.as_ref().map(BranchName::as_str);
                let is_tracking = remote_ref.is_some() && upstream == remote_ref;
                if is_tracking && (local_tracking_hit.is_none() || is_default_name) {
                    local_tracking_hit = Some(branch);
                }
            }
            BranchKind::Remote => {
                if remote_ref == Some(branch.name.as_str()) {
                    remote_hit = Some(branch);
                }
            }
        }
    }
    local_tracking_hit.or(local_hit).or(remote_hit)
}

pub async fn find_default_branch(
    git: &Git,
    repository: &Repository,
    branches: &[Branch],
    default_remote: Option<&RemoteName>,
) -> Result<Option<Branch>, GitError> {
    let upstream = RemoteName::new(UPSTREAM_REMOTE_NAME).ok();
    let remote_name = if repository.is_fork_contributing_to_parent() {
        upstream.as_ref()
    } else {
        default_remote
    };
    let remote_head = match remote_name {
        Some(name) => get_remote_head(git, repository, name).await?,
        None => None,
    };
    let default_name = match &remote_head {
        Some(head) => head.clone(),
        None => get_default_branch(git).await?,
    };
    let remote_ref = remote_head
        .as_ref()
        .zip(remote_name)
        .map(|(head, remote)| format!("{remote}/{head}"));
    Ok(pick_default_branch(branches, default_name.as_str(), remote_ref.as_deref()).cloned())
}

fn current_remote(tip: &Tip, remotes: &[Remote]) -> Option<Remote> {
    let tracked = tip
        .branch()
        .and_then(Branch::upstream_remote_name)
        .and_then(|name| remotes.iter().find(|remote| remote.name == name));
    tracked.or_else(|| find_default_remote(remotes)).cloned()
}

async fn last_fetched(repository: &Repository) -> Option<SystemTime> {
    let path = repository.resolved_git_dir().join(FETCH_HEAD);
    let metadata = async_fs::metadata(path).await.ok()?;
    if metadata.len() == 0 {
        return None;
    }
    metadata.modified().ok()
}

pub async fn load_snapshot(
    git: &Git,
    repository: &Repository,
) -> Result<RepositorySnapshot, GitError> {
    let status = get_status(git, repository, UntrackedFiles::All).await?;
    let tip = status.as_ref().map_or_default(Tip::from_status);
    let branches = merge_remote_and_local_branches(get_branches(git, repository, &[]).await?);
    let remotes = get_remotes(git, repository).await?;
    let default_remote_name = find_default_remote(&remotes).map(|remote| &remote.name);
    let default_branch =
        find_default_branch(git, repository, &branches, default_remote_name).await?;
    let recent_branches =
        load_recent_branches(git, repository, &branches, default_branch.as_ref()).await;
    Ok(RepositorySnapshot {
        current_remote: current_remote(&tip, &remotes),
        last_fetched: last_fetched(repository).await,
        commit_author: get_author_identity(git, repository).await?,
        status,
        tip,
        branches,
        default_branch,
        recent_branches,
        remotes,
    })
}

#[cfg(test)]
mod tests;
