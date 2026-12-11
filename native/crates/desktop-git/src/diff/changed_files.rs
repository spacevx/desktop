use desktop_models::Repository;

use crate::{
    Git, GitCommand, GitError, GitErrorKind, GitOutput,
    changeset::{ChangesetData, parse_raw_log_with_numstat},
    diff_index::NULL_TREE_SHA,
    merge::get_merge_base,
};

const RANGE_OPERATION_NAME: &str = "getCommitRangeChangedFiles";

pub async fn get_branch_merge_base_changed_files(
    git: &Git,
    repository: &Repository,
    base_branch_name: &str,
    comparison_branch_name: &str,
    latest_comparison_branch_commit_ref: &str,
) -> Result<Option<ChangesetData>, GitError> {
    let merge_base_commit =
        get_merge_base(git, repository, base_branch_name, comparison_branch_name).await?;
    let Some(merge_base_commit) = merge_base_commit else {
        return Ok(None);
    };
    let command = GitCommand::new("getBranchMergeBaseChangedFiles", &repository.path).args([
        "diff",
        "--merge-base",
        "-C",
        "-M",
        "-z",
        "--raw",
        "--numstat",
        "--end-of-options",
        base_branch_name,
        comparison_branch_name,
        "--",
    ]);
    let output = git.run(command).await?;
    parse_raw_log_with_numstat(
        &output.stdout_text(),
        latest_comparison_branch_commit_ref,
        merge_base_commit.as_str(),
    )
    .map(Some)
}

async fn run_commit_range_changed_files(
    git: &Git,
    repository: &Repository,
    oldest_commit_ref: &str,
    latest_commit_ref: &str,
) -> Result<GitOutput, GitError> {
    let command = GitCommand::new(RANGE_OPERATION_NAME, &repository.path)
        .args([
            "diff",
            oldest_commit_ref,
            latest_commit_ref,
            "-C",
            "-M",
            "-z",
            "--raw",
            "--numstat",
            "--",
        ])
        .expected_errors(&[GitErrorKind::BadRevision]);
    git.run(command).await
}

pub async fn get_commit_range_changed_files(
    git: &Git,
    repository: &Repository,
    shas: &[impl AsRef<str>],
) -> Result<ChangesetData, GitError> {
    let (Some(oldest), Some(latest)) = (shas.first(), shas.last()) else {
        return Err(GitError::unexpected(
            RANGE_OPERATION_NAME,
            "No commits to diff...",
        ));
    };
    let latest = latest.as_ref();
    let mut oldest_commit_ref = format!("{}^", oldest.as_ref());
    let mut output =
        run_commit_range_changed_files(git, repository, &oldest_commit_ref, latest).await?;
    if output.error == Some(GitErrorKind::BadRevision) {
        NULL_TREE_SHA.clone_into(&mut oldest_commit_ref);
        output =
            run_commit_range_changed_files(git, repository, &oldest_commit_ref, latest).await?;
    }
    parse_raw_log_with_numstat(&output.stdout_text(), latest, &oldest_commit_ref)
}
