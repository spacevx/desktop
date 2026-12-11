use std::path::Path;

use desktop_models::{CommitSha, RebaseInternalState, Repository};

use crate::git_dir;

mod operation;
mod progress;
mod snapshot;

pub(crate) use self::progress::RebaseProgressParser;
pub use self::{
    operation::{REBASE_BACKEND_ARGUMENTS, RebaseResult, abort_rebase, continue_rebase, rebase},
    progress::{RebaseProgressCallback, format_rebase_value, multi_commit_progress},
    snapshot::{RebaseSnapshot, get_rebase_snapshot},
};

const REBASE_HEAD: &str = "REBASE_HEAD";
const REBASE_DIRECTORY: &str = "rebase-merge";
const ORIGINAL_HEAD_FILE: &str = "orig-head";
const HEAD_NAME_FILE: &str = "head-name";
const ONTO_FILE: &str = "onto";
const LOCAL_BRANCH_PREFIX: &str = "refs/heads/";

async fn is_rebase_head_set(repository: &Repository) -> bool {
    git_dir::contains(repository, REBASE_HEAD).await
}

async fn read_rebase_file(repository: &Repository, name: &str) -> Option<String> {
    git_dir::read_text(repository, Path::new(REBASE_DIRECTORY).join(name))
        .await
        .ok()
}

fn target_branch_of(head_name: String) -> String {
    match head_name.strip_prefix(LOCAL_BRANCH_PREFIX) {
        Some(branch) => branch.trim().to_owned(),
        None => head_name,
    }
}

pub async fn get_rebase_internal_state(repository: &Repository) -> Option<RebaseInternalState> {
    if !is_rebase_head_set(repository).await {
        return None;
    }
    let original_branch_tip = read_rebase_file(repository, ORIGINAL_HEAD_FILE).await?;
    let head_name = read_rebase_file(repository, HEAD_NAME_FILE).await?;
    let base_branch_tip = read_rebase_file(repository, ONTO_FILE).await?;
    Some(RebaseInternalState {
        target_branch: target_branch_of(head_name),
        base_branch_tip: CommitSha::new(base_branch_tip.trim()).ok()?,
        original_branch_tip: CommitSha::new(original_branch_tip.trim()).ok()?,
    })
}

#[cfg(test)]
mod operation_tests;
#[cfg(test)]
mod tests;
