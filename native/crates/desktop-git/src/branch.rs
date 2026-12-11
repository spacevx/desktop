use std::{collections::BTreeMap, sync::LazyLock};

use desktop_models::{Branch, BranchName, CommitSha, Remote, Repository};
use regex::Regex;

use crate::{
    ForEachRefFormat, Git, GitCommand, GitError, GitErrorKind, delete_ref,
    env_for_remote_operation, format_as_local_ref,
};

const UNRESOLVED_ANCESTOR_EXIT_CODE: i32 = 1;
const MALFORMED_REF_EXIT_CODE: i32 = 129;
const GET_BRANCH_NAMES: &str = "getBranchNames";
const MERGED_BRANCHES: &str = "mergedBranches";

const NAME_FORMAT: ForEachRefFormat<1> = ForEachRefFormat::new(["%(refname:short)"]);
const MERGED_FORMAT: ForEachRefFormat<2> = ForEachRefFormat::new(["%(objectname)", "%(refname)"]);

static EXISTING_BRANCH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new("fatal: a branch named '(.+?)' already exists").ok());

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BranchTracking {
    #[default]
    Default,
    NoTrack,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RenameForce {
    #[default]
    WhenOnlyCaseDiffers,
    Always,
    Never,
}

impl RenameForce {
    const fn flag(self) -> &'static str {
        match self {
            Self::Always => "-M",
            Self::WhenOnlyCaseDiffers | Self::Never => "-m",
        }
    }
}

pub async fn create_branch(
    git: &Git,
    repository: &Repository,
    name: &BranchName,
    start_point: Option<&str>,
    tracking: BranchTracking,
) -> Result<(), GitError> {
    let no_track = match tracking {
        BranchTracking::Default => None,
        BranchTracking::NoTrack => Some("--no-track"),
    };
    let command = GitCommand::new("createBranch", &repository.path)
        .arg("branch")
        .args(no_track)
        .args(["--", name.as_str()])
        .args(start_point);
    git.run(command).await.map(drop)
}

pub async fn get_branch_names(git: &Git, repository: &Repository) -> Result<Vec<String>, GitError> {
    let command = GitCommand::new(GET_BRANCH_NAMES, &repository.path)
        .arg("branch")
        .arg(NAME_FORMAT.argument());
    let output = git.run(command).await?;
    let stdout = output.stdout_text();
    let names = NAME_FORMAT.parse(GET_BRANCH_NAMES, &stdout)?;
    Ok(names.into_iter().map(|[name]| name.to_owned()).collect())
}

async fn run_rename(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    new_name: &BranchName,
    flag: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("renameBranch", &repository.path).args([
        "branch",
        flag,
        branch.name_without_remote(),
        new_name.as_str(),
    ]);
    git.run(command).await.map(drop)
}

fn is_case_only_conflict(error: &GitError, new_name: &BranchName) -> bool {
    if !error.is_kind(GitErrorKind::BranchAlreadyExists) {
        return false;
    }
    let Some(failure) = error.failure() else {
        return false;
    };
    let stderr = failure.output.stderr_text();
    EXISTING_BRANCH
        .as_ref()
        .and_then(|pattern| pattern.captures(&stderr))
        .and_then(|captures| captures.get(1))
        .is_some_and(|existing| {
            existing.as_str().to_lowercase() == new_name.as_str().to_lowercase()
        })
}

pub async fn rename_branch(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    new_name: &BranchName,
    force: RenameForce,
) -> Result<(), GitError> {
    let Err(error) = run_rename(git, repository, branch, new_name, force.flag()).await else {
        return Ok(());
    };
    if force != RenameForce::WhenOnlyCaseDiffers || !is_case_only_conflict(&error, new_name) {
        return Err(error);
    }
    let Ok(names) = get_branch_names(git, repository).await else {
        return Err(error);
    };
    if names.iter().any(|name| name == new_name.as_str()) {
        return Err(error);
    }
    run_rename(
        git,
        repository,
        branch,
        new_name,
        RenameForce::Always.flag(),
    )
    .await
}

pub async fn delete_local_branch(
    git: &Git,
    repository: &Repository,
    branch_name: &BranchName,
) -> Result<(), GitError> {
    let command = GitCommand::new("deleteLocalBranch", &repository.path).args([
        "branch",
        "-D",
        branch_name.as_str(),
    ]);
    git.run(command).await.map(drop)
}

pub async fn delete_remote_branch(
    git: &Git,
    repository: &Repository,
    remote: &Remote,
    remote_branch_name: &str,
) -> Result<(), GitError> {
    let refspec = format!(":{remote_branch_name}");
    let command = GitCommand::new("deleteRemoteBranch", &repository.path)
        .args(["push", "--", remote.name.as_str(), refspec.as_str()])
        .envs(env_for_remote_operation(git, &remote.url).await)
        .expected_errors(&[GitErrorKind::BranchDeletionFailed]);
    let output = git.run(command).await?;
    if output.error == Some(GitErrorKind::BranchDeletionFailed) {
        let reference = format!("refs/remotes/{}/{remote_branch_name}", remote.name);
        delete_ref(git, repository, &reference, None).await?;
    }
    Ok(())
}

pub async fn get_branches_pointed_at(
    git: &Git,
    repository: &Repository,
    commitish: &str,
) -> Result<Option<Vec<String>>, GitError> {
    let points_at = format!("--points-at={commitish}");
    let command = GitCommand::new("branchPointedAt", &repository.path)
        .args(["branch", points_at.as_str(), "--format=%(refname:short)"])
        .success_exit_codes(&[0, UNRESOLVED_ANCESTOR_EXIT_CODE, MALFORMED_REF_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code != 0 {
        return Ok(None);
    }
    let stdout = output.stdout_text();
    let mut names: Vec<String> = stdout.split('\n').map(str::to_owned).collect();
    names.pop();
    Ok(Some(names))
}

pub async fn get_merged_branches(
    git: &Git,
    repository: &Repository,
    branch_name: &BranchName,
) -> Result<BTreeMap<String, CommitSha>, GitError> {
    let canonical_branch_reference = format_as_local_ref(branch_name.as_str());
    let command = GitCommand::new(MERGED_BRANCHES, &repository.path)
        .arg("branch")
        .arg(MERGED_FORMAT.argument())
        .args(["--merged", branch_name.as_str()]);
    let output = git.run(command).await?;
    let stdout = output.stdout_text();
    let mut merged_branches = BTreeMap::new();
    for [sha, canonical_reference] in MERGED_FORMAT.parse(MERGED_BRANCHES, &stdout)? {
        if canonical_reference != canonical_branch_reference {
            merged_branches.insert(canonical_reference.to_owned(), CommitSha::new(sha)?);
        }
    }
    Ok(merged_branches)
}

#[cfg(test)]
mod tests;
