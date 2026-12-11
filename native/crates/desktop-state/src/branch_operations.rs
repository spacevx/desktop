use desktop_git::{
    CheckoutOptions, Git, RenameForce, checkout_branch, create_branch, create_tag,
    delete_local_branch, delete_remote_branch, delete_tag, get_branches,
    get_last_desktop_stash_entry_for_branch, get_remote_url, move_stash_entry, rename_branch,
};
use desktop_models::{Branch, BranchKind, BranchName, Remote, RemoteName, Repository};

use crate::{BranchCreation, StateError, Storage, add_tag_to_push, remove_tag_to_push};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpstreamDeletion {
    Keep,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchDeletion {
    pub branch: Branch,
    pub upstream: UpstreamDeletion,
    pub checkout_first: Option<Branch>,
    pub current_remote: Option<Remote>,
    pub remotes: Vec<Remote>,
}

pub async fn create_branch_from(
    git: &Git,
    repository: &Repository,
    creation: &BranchCreation,
) -> Result<Option<Branch>, StateError> {
    create_branch(
        git,
        repository,
        &creation.name,
        creation.start_point.as_deref(),
        creation.tracking,
    )
    .await?;
    let reference = format!("refs/heads/{}", creation.name);
    let branches = get_branches(git, repository, &[reference.as_str()]).await?;
    Ok(branches
        .into_iter()
        .find(|branch| branch.kind == BranchKind::Local && branch.name == creation.name))
}

pub async fn rename_branch_with_stash(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    new_name: &BranchName,
) -> Result<(), StateError> {
    rename_branch(git, repository, branch, new_name, RenameForce::default()).await?;
    let stash =
        get_last_desktop_stash_entry_for_branch(git, repository, branch.name.as_str()).await?;
    if let Some(stash) = stash {
        move_stash_entry(git, repository, &stash, new_name.as_str()).await?;
    }
    Ok(())
}

async fn find_remote(
    git: &Git,
    repository: &Repository,
    remotes: &[Remote],
    name: &RemoteName,
) -> Result<Remote, StateError> {
    if let Some(remote) = remotes.iter().find(|remote| &remote.name == name) {
        return Ok(remote.clone());
    }
    let url = get_remote_url(git, repository, name)
        .await
        .inspect_err(|error| log::debug!("Could not get remote URL: {error}"))
        .ok()
        .flatten();
    url.map(|url| Remote {
        name: name.clone(),
        url,
    })
    .ok_or_else(|| StateError::Message(format!("Could not determine remote url from: {name}.")))
}

async fn delete_only_remote_branch(
    git: &Git,
    repository: &Repository,
    deletion: &BranchDeletion,
) -> Result<(), StateError> {
    let branch = &deletion.branch;
    let name = branch.remote_name().ok_or_else(|| {
        StateError::Message(format!(
            "Could not determine remote name from: {}.",
            branch.reference
        ))
    })?;
    let remote = find_remote(git, repository, &deletion.remotes, &name).await?;
    delete_remote_branch(git, repository, &remote, branch.name_without_remote()).await?;
    log::info!(
        "Deleted branch {} (was {})",
        branch.name,
        branch.tip.as_str()
    );
    Ok(())
}

async fn delete_upstream(
    git: &Git,
    repository: &Repository,
    deletion: &BranchDeletion,
) -> Result<(), StateError> {
    let branch = &deletion.branch;
    let (Some(remote_name), Some(upstream)) = (
        branch.upstream_remote_name(),
        branch.upstream_without_remote(),
    ) else {
        return Ok(());
    };
    let remote = find_remote(git, repository, &deletion.remotes, &remote_name).await?;
    delete_remote_branch(git, repository, &remote, upstream).await?;
    Ok(())
}

pub async fn delete_branch(
    git: &Git,
    repository: &Repository,
    deletion: &BranchDeletion,
) -> Result<(), StateError> {
    if deletion.branch.kind == BranchKind::Remote {
        return delete_only_remote_branch(git, repository, deletion).await;
    }
    if let Some(target) = &deletion.checkout_first {
        let options = match &deletion.current_remote {
            Some(remote) => CheckoutOptions::default().with_current_remote(remote),
            None => CheckoutOptions::default(),
        };
        checkout_branch(git, repository, target, options).await?;
    }
    delete_local_branch(git, repository, &deletion.branch.name).await?;
    match deletion.upstream {
        UpstreamDeletion::Keep => Ok(()),
        UpstreamDeletion::Delete => delete_upstream(git, repository, deletion).await,
    }
}

pub async fn create_tag_to_push(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
    name: &str,
    target: &str,
) -> Result<(), StateError> {
    create_tag(git, repository, name, target).await?;
    add_tag_to_push(storage, repository.id, name)
}

pub async fn delete_tag_to_push(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
    name: &str,
) -> Result<(), StateError> {
    delete_tag(git, repository, name).await?;
    remove_tag_to_push(storage, repository.id, name)
}

#[cfg(test)]
mod tests;
