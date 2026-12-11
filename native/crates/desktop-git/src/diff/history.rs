use desktop_models::{Diff, Repository};

use crate::{Git, GitCommand, GitError, GitErrorKind, GitOutput, diff_index::NULL_TREE_SHA};

use super::{
    build::{DiffContext, build_diff},
    file::{ChangedFile, WhitespaceChanges},
};

const RANGE_OPERATION_NAME: &str = "getCommitsDiff";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergeBaseDiffRequest<'a> {
    pub base_branch_name: &'a str,
    pub comparison_branch_name: &'a str,
    pub latest_commit: &'a str,
    pub whitespace: WhitespaceChanges,
}

pub async fn get_commit_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    commitish: &str,
    whitespace: WhitespaceChanges,
) -> Result<Diff, GitError> {
    let command = GitCommand::new("getCommitDiff", &repository.path)
        .args(["log", commitish])
        .args(whitespace.flag())
        .args([
            "-m",
            "-1",
            "--first-parent",
            "--patch-with-raw",
            "--format=",
            "-z",
            "--no-color",
            "--",
        ])
        .args(file.pathspecs());
    let output = git.run(command).await?;
    let context = DiffContext::new(commitish, commitish);
    build_diff(git, repository, file, &output.stdout, &context).await
}

pub async fn get_branch_merge_base_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    request: &MergeBaseDiffRequest<'_>,
) -> Result<Diff, GitError> {
    let command = GitCommand::new("getBranchMergeBaseDiff", &repository.path)
        .args(["diff", "--merge-base"])
        .args(request.whitespace.flag())
        .args([
            "--no-ext-diff",
            "--patch-with-raw",
            "-z",
            "--no-color",
            "--end-of-options",
            request.base_branch_name,
            request.comparison_branch_name,
            "--",
        ])
        .args(file.pathspecs());
    let output = git.run(command).await?;
    let context = DiffContext::new(request.latest_commit, request.latest_commit);
    build_diff(git, repository, file, &output.stdout, &context).await
}

struct RangeDiffRequest<'a> {
    oldest_commit_ref: &'a str,
    latest_commit: &'a str,
    whitespace: WhitespaceChanges,
}

async fn run_commit_range_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    request: &RangeDiffRequest<'_>,
) -> Result<GitOutput, GitError> {
    let command = GitCommand::new(RANGE_OPERATION_NAME, &repository.path)
        .args(["diff", request.oldest_commit_ref, request.latest_commit])
        .args(request.whitespace.flag())
        .args([
            "--no-ext-diff",
            "--patch-with-raw",
            "--format=",
            "-z",
            "--no-color",
            "--",
        ])
        .args(file.pathspecs())
        .expected_errors(&[GitErrorKind::BadRevision]);
    git.run(command).await
}

pub async fn get_commit_range_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    commits: &[impl AsRef<str>],
    whitespace: WhitespaceChanges,
) -> Result<Diff, GitError> {
    let (Some(oldest_commit), Some(latest_commit)) = (commits.first(), commits.last()) else {
        return Err(GitError::unexpected(
            RANGE_OPERATION_NAME,
            "No commits to diff...",
        ));
    };
    let (oldest_commit, latest_commit) = (oldest_commit.as_ref(), latest_commit.as_ref());
    let parent = format!("{oldest_commit}^");
    let mut request = RangeDiffRequest {
        oldest_commit_ref: &parent,
        latest_commit,
        whitespace,
    };
    let mut output = run_commit_range_diff(git, repository, file, &request).await?;
    let mut oldest_commit = oldest_commit;
    if output.error == Some(GitErrorKind::BadRevision) {
        oldest_commit = NULL_TREE_SHA;
        request.oldest_commit_ref = NULL_TREE_SHA;
        output = run_commit_range_diff(git, repository, file, &request).await?;
    }
    let context = DiffContext::new(latest_commit, oldest_commit);
    build_diff(git, repository, file, &output.stdout, &context).await
}
