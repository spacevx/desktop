use desktop_models::{CommitOneLine, CommitSha, MultiCommitOperationProgress, Repository};

use super::{
    ONTO_FILE, ORIGINAL_HEAD_FILE, is_rebase_head_set, progress::multi_commit_progress,
    read_rebase_file,
};
use crate::{Git, GitError, get_commits_between_commits};

const NEXT_PATCH_FILE: &str = "msgnum";
const LAST_PATCH_FILE: &str = "end";

#[derive(Clone, Debug, PartialEq)]
pub struct RebaseSnapshot {
    pub progress: MultiCommitOperationProgress,
    pub commits: Vec<CommitOneLine>,
}

async fn read_count(repository: &Repository, name: &str) -> Option<usize> {
    let text = read_rebase_file(repository, name).await?;
    let count = text.trim().parse().ok();
    if count.is_none() {
        log::warn!("found '{text}' in .git/rebase-merge/{name} which could not be parsed");
    }
    count.filter(|count| *count > 0)
}

async fn read_sha(repository: &Repository, name: &str) -> Option<CommitSha> {
    CommitSha::new(read_rebase_file(repository, name).await?.trim()).ok()
}

pub async fn get_rebase_snapshot(
    git: &Git,
    repository: &Repository,
) -> Result<Option<RebaseSnapshot>, GitError> {
    if !is_rebase_head_set(repository).await {
        return Ok(None);
    }
    let (Some(next), Some(last), Some(original_branch_tip), Some(base_branch_tip)) = (
        read_count(repository, NEXT_PATCH_FILE).await,
        read_count(repository, LAST_PATCH_FILE).await,
        read_sha(repository, ORIGINAL_HEAD_FILE).await,
        read_sha(repository, ONTO_FILE).await,
    ) else {
        return Ok(None);
    };
    let commits =
        get_commits_between_commits(git, repository, &base_branch_tip, &original_branch_tip)
            .await?;
    let Some(commits) = commits.filter(|commits| !commits.is_empty()) else {
        return Ok(None);
    };
    let summary = next
        .checked_sub(1)
        .and_then(|index| commits.get(index))
        .map_or_else(String::new, |commit| commit.summary.clone());
    Ok(Some(RebaseSnapshot {
        progress: multi_commit_progress(next, last, summary),
        commits,
    }))
}
