use std::path::Path;

use desktop_models::{CommitOneLine, CommitSha, Repository};

use crate::{Git, get_commits_between_commits, git_dir};

const REBASE_DIRECTORY: &str = "rebase-merge";
const ORIGINAL_HEAD_FILE: &str = "orig-head";
const ONTO_FILE: &str = "onto";

async fn read_sha(repository: &Repository, name: &str) -> Option<CommitSha> {
    let text = git_dir::read_text(repository, Path::new(REBASE_DIRECTORY).join(name))
        .await
        .ok()?;
    CommitSha::new(text.trim()).ok()
}

pub(super) async fn rebase_snapshot_commits(
    git: &Git,
    repository: &Repository,
) -> Vec<CommitOneLine> {
    let (Some(original), Some(onto)) = (
        read_sha(repository, ORIGINAL_HEAD_FILE).await,
        read_sha(repository, ONTO_FILE).await,
    ) else {
        return Vec::new();
    };
    get_commits_between_commits(git, repository, &onto, &original)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}
