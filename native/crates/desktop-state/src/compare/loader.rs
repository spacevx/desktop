use desktop_git::{
    Git, GitError, LogOptions, MergeTreeResult, determine_mergeability, get_ahead_behind,
    get_commits, rev_range, rev_symmetric_difference,
};
use desktop_models::{AheadBehind, Branch, CompareResult, Repository};

use super::{AheadBehindKey, ComparisonMode};

pub async fn load_comparison(
    git: &Git,
    repository: &Repository,
    base: &Branch,
    branch: &Branch,
    mode: ComparisonMode,
) -> Result<Option<CompareResult>, GitError> {
    let symmetric = rev_symmetric_difference(base.name.as_str(), branch.name.as_str());
    let Some(ahead_behind) = get_ahead_behind(git, repository, &symmetric).await? else {
        return Ok(None);
    };
    let range = match mode {
        ComparisonMode::Ahead => rev_range(branch.name.as_str(), base.name.as_str()),
        ComparisonMode::Behind => rev_range(base.name.as_str(), branch.name.as_str()),
    };
    let limit = usize::try_from(mode.count(ahead_behind)).unwrap_or(usize::MAX);
    let options = LogOptions {
        revision_range: Some(&range),
        limit: Some(limit),
        ..LogOptions::default()
    };
    let commits = get_commits(git, repository, options).await?;
    Ok(Some(CompareResult {
        ahead_behind,
        commits,
    }))
}

pub async fn load_comparison_merge_status(
    git: &Git,
    repository: &Repository,
    current: &Branch,
    branch: &Branch,
) -> Option<MergeTreeResult> {
    determine_mergeability(git, repository, &current.tip, &branch.tip)
        .await
        .inspect_err(|error| {
            log::warn!(
                "Error occurred while trying to merge {} ({}) and {} ({}): {error}",
                current.name.as_str(),
                current.tip.as_str(),
                branch.name.as_str(),
                branch.tip.as_str()
            );
        })
        .ok()
}

pub async fn load_branch_ahead_behind(
    git: &Git,
    repository: &Repository,
    key: &AheadBehindKey,
) -> Option<AheadBehind> {
    let range = rev_symmetric_difference(key.from.as_str(), key.to.as_str());
    get_ahead_behind(git, repository, &range)
        .await
        .inspect_err(|error| log::error!("Failed calculating ahead/behind status: {error}"))
        .ok()
        .flatten()
}
