use desktop_models::{AheadBehind, Branch, BranchKind, CommitOneLine, CommitSha, Repository};

use crate::{Git, GitCommand, GitError, GitErrorKind};

const HEAD: &str = "HEAD";
const FULL_SHA_LENGTH: usize = 40;
const MISSING_REVISION_EXIT_CODE: i32 = 128;

pub fn rev_range(from: &str, to: &str) -> String {
    format!("{from}..{to}")
}

pub fn rev_range_inclusive(from: &str, to: &str) -> String {
    format!("{from}^..{to}")
}

pub fn rev_symmetric_difference(from: &str, to: &str) -> String {
    format!("{from}...{to}")
}

fn parse_ahead_behind(stdout: &str) -> Option<AheadBehind> {
    let mut pieces = stdout.split('\t');
    let (Some(ahead), Some(behind), None) = (pieces.next(), pieces.next(), pieces.next()) else {
        return None;
    };
    Some(AheadBehind {
        ahead: ahead.trim().parse().ok()?,
        behind: behind.trim().parse().ok()?,
    })
}

pub async fn get_ahead_behind(
    git: &Git,
    repository: &Repository,
    range: &str,
) -> Result<Option<AheadBehind>, GitError> {
    let command = GitCommand::new("getAheadBehind", &repository.path)
        .args([
            "rev-list",
            "--left-right",
            "--count",
            "--end-of-options",
            range,
            "--",
        ])
        .expected_errors(&[GitErrorKind::BadRevision]);
    let output = git.run(command).await?;
    if matches!(output.error, Some(GitErrorKind::BadRevision)) {
        return Ok(None);
    }
    Ok(parse_ahead_behind(&output.stdout_text()))
}

pub async fn get_branch_ahead_behind(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
) -> Result<Option<AheadBehind>, GitError> {
    let upstream = match branch.kind {
        BranchKind::Remote => None,
        BranchKind::Local => branch.upstream.as_ref(),
    };
    let Some(upstream) = upstream else {
        return Ok(None);
    };
    let range = rev_symmetric_difference(branch.name.as_str(), upstream.as_str());
    get_ahead_behind(git, repository, &range).await
}

pub async fn get_commits_between_commits(
    git: &Git,
    repository: &Repository,
    base: &CommitSha,
    target: &CommitSha,
) -> Result<Option<Vec<CommitOneLine>>, GitError> {
    let range = rev_range(base.as_str(), target.as_str());
    get_commits_in_range(git, repository, &range).await
}

fn parse_commit_line(line: &str) -> Option<CommitOneLine> {
    let (sha, summary) = line.split_once(' ')?;
    let is_full_sha = sha.len() == FULL_SHA_LENGTH
        && sha
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    if !is_full_sha {
        return None;
    }
    Some(CommitOneLine {
        sha: CommitSha::new(sha).ok()?,
        summary: summary.to_owned(),
    })
}

pub async fn get_commits_in_range(
    git: &Git,
    repository: &Repository,
    range: &str,
) -> Result<Option<Vec<CommitOneLine>>, GitError> {
    let command = GitCommand::new("getCommitsInRange", &repository.path)
        .args([
            "rev-list",
            "--reverse",
            "--oneline",
            "--no-abbrev-commit",
            "--end-of-options",
            range,
            "--",
        ])
        .expected_errors(&[GitErrorKind::BadRevision]);
    let output = git.run(command).await?;
    if matches!(output.error, Some(GitErrorKind::BadRevision)) {
        return Ok(None);
    }
    let commits = output
        .stdout_text()
        .split('\n')
        .filter_map(parse_commit_line)
        .collect();
    Ok(Some(commits))
}

pub async fn do_merge_commits_exist_after_commit(
    git: &Git,
    repository: &Repository,
    commit_ref: Option<&str>,
) -> Result<bool, GitError> {
    let revision =
        commit_ref.map_or_else(|| HEAD.to_owned(), |commit_ref| rev_range(commit_ref, HEAD));
    let command = GitCommand::new("doMergeCommitsExistAfterCommit", &repository.path)
        .args([
            "rev-list",
            "-1",
            "--merges",
            "--end-of-options",
            revision.as_str(),
            "--",
        ])
        .success_exit_codes(&[0, MISSING_REVISION_EXIT_CODE]);
    let output = git.run(command).await?;
    Ok(!output.stdout.is_empty())
}

#[cfg(test)]
mod tests;
