use std::collections::HashSet;

use desktop_models::{Commit, CommitOneLine, CommitSha, Repository};

use crate::{
    Git, GitError, InteractiveRebaseAction, InteractiveRebaseOptions, InteractiveRebaseResult,
    LogOptions, RebaseProgressCallback, get_commits, rebase_interactive, rev_range,
};

const PICK: &str = "pick";
const SQUASH: &str = "squash";

pub struct SquashRequest<'a> {
    pub to_squash: &'a [Commit],
    pub squash_onto: &'a Commit,
    pub last_retained_commit_ref: Option<&'a str>,
    pub commit_message: String,
}

pub(crate) fn todo_line(action: &str, commit: &CommitOneLine) -> String {
    format!("{action} {} {}\n", commit.sha, commit.summary)
}

fn refused(message: &str) -> GitError {
    GitError::Refused(message.to_owned())
}

pub fn squash_todo(
    commits: &[CommitOneLine],
    to_squash: &[CommitSha],
    squash_onto: &CommitSha,
) -> Result<String, GitError> {
    if to_squash.is_empty() {
        return Err(refused("[squash] No commits provided to squash."));
    }
    let to_squash: HashSet<&CommitSha> = to_squash.iter().collect();
    if to_squash.contains(squash_onto) {
        return Err(refused(
            "[squash] The commits to squash cannot contain the commit to squash onto.",
        ));
    }
    if commits.is_empty() {
        return Err(refused(
            "[squash] Could not find commits in log for last retained commit ref.",
        ));
    }
    let mut todo = String::new();
    let mut is_onto_found = false;
    let mut at_squash = Vec::new();
    let mut after_squash = Vec::new();
    for commit in commits.iter().rev() {
        if to_squash.contains(&commit.sha) {
            if is_onto_found {
                todo.push_str(&todo_line(SQUASH, commit));
            } else {
                at_squash.push(commit);
            }
        } else if commit.sha == *squash_onto {
            is_onto_found = true;
            at_squash.push(commit);
            for (index, replayed) in at_squash.iter().enumerate() {
                let action = if index == 0 { PICK } else { SQUASH };
                todo.push_str(&todo_line(action, replayed));
            }
        } else if is_onto_found {
            after_squash.push(commit);
        } else {
            todo.push_str(&todo_line(PICK, commit));
        }
    }
    for commit in after_squash {
        todo.push_str(&todo_line(PICK, commit));
    }
    if !is_onto_found {
        return Err(refused(
            "[squash] The commit to squash onto was not in the log. Continuing would result in dropping the commits in the toSquash array.",
        ));
    }
    Ok(todo)
}

pub(crate) async fn commits_since(
    git: &Git,
    repository: &Repository,
    last_retained_commit_ref: Option<&str>,
) -> Result<Vec<CommitOneLine>, GitError> {
    let range = last_retained_commit_ref.map(|reference| rev_range(reference, "HEAD"));
    let options = LogOptions {
        revision_range: range.as_deref(),
        ..LogOptions::default()
    };
    let commits = get_commits(git, repository, options).await?;
    Ok(commits
        .into_iter()
        .map(|commit| CommitOneLine {
            sha: commit.sha,
            summary: commit.summary,
        })
        .collect())
}

fn one_line(commit: &Commit) -> CommitOneLine {
    CommitOneLine {
        sha: commit.sha.clone(),
        summary: commit.summary.clone(),
    }
}

pub async fn squash(
    git: &Git,
    repository: &Repository,
    request: SquashRequest<'_>,
    progress: Option<RebaseProgressCallback>,
) -> Result<InteractiveRebaseResult, GitError> {
    let commits = commits_since(git, repository, request.last_retained_commit_ref).await?;
    let to_squash: Vec<CommitSha> = request
        .to_squash
        .iter()
        .map(|commit| commit.sha.clone())
        .collect();
    let todo = squash_todo(&commits, &to_squash, &request.squash_onto.sha)?;
    let mut involved: Vec<CommitOneLine> = request.to_squash.iter().map(one_line).collect();
    involved.push(one_line(request.squash_onto));
    let options = InteractiveRebaseOptions {
        action: InteractiveRebaseAction::Squash,
        commit_message: Some(request.commit_message),
        commits: involved,
        progress,
    };
    rebase_interactive(
        git,
        repository,
        &todo,
        request.last_retained_commit_ref,
        options,
    )
    .await
}

#[cfg(test)]
mod tests;
