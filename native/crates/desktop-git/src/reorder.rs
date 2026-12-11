use std::collections::HashSet;

use desktop_models::{Commit, CommitOneLine, CommitSha, Repository};

use crate::{
    Git, GitError, InteractiveRebaseAction, InteractiveRebaseOptions, InteractiveRebaseResult,
    RebaseProgressCallback, rebase_interactive,
    squash::{commits_since, todo_line},
};

const PICK: &str = "pick";

pub struct ReorderRequest<'a> {
    pub to_move: &'a [Commit],
    pub before_commit: Option<&'a Commit>,
    pub last_retained_commit_ref: Option<&'a str>,
}

fn refused(message: &str) -> GitError {
    GitError::Refused(message.to_owned())
}

fn picks<'a>(commits: impl IntoIterator<Item = &'a CommitOneLine>) -> String {
    commits
        .into_iter()
        .map(|commit| todo_line(PICK, commit))
        .collect()
}

pub fn reorder_todo(
    commits: &[CommitOneLine],
    to_move: &[CommitSha],
    before_commit: Option<&CommitSha>,
) -> Result<String, GitError> {
    if to_move.is_empty() {
        return Err(refused("[reorder] No commits provided to reorder."));
    }
    if commits.is_empty() {
        return Err(refused(
            "[reorder] Could not find commits in log for last retained commit ref.",
        ));
    }
    let to_move: HashSet<&CommitSha> = to_move.iter().collect();
    let mut todo = String::new();
    let mut is_base_found = false;
    let mut before_base = Vec::new();
    let mut after_reorder = Vec::new();
    for commit in commits.iter().rev() {
        if to_move.contains(&commit.sha) {
            if is_base_found {
                todo.push_str(&todo_line(PICK, commit));
            } else {
                before_base.push(commit);
            }
        } else if before_commit == Some(&commit.sha) {
            is_base_found = true;
            after_reorder.push(commit);
            todo.push_str(&picks(before_base.iter().copied()));
        } else if is_base_found {
            after_reorder.push(commit);
        } else {
            todo.push_str(&todo_line(PICK, commit));
        }
    }
    todo.push_str(&picks(after_reorder));
    match before_commit {
        None => todo.push_str(&picks(before_base)),
        Some(_) if !is_base_found => {
            return Err(refused(
                "[reorder] The base commit onto was not in the log. Continuing would result in dropping the commits in the toMove array.",
            ));
        }
        Some(_) => {}
    }
    Ok(todo)
}

pub async fn reorder(
    git: &Git,
    repository: &Repository,
    request: ReorderRequest<'_>,
    progress: Option<RebaseProgressCallback>,
) -> Result<InteractiveRebaseResult, GitError> {
    let commits = commits_since(git, repository, request.last_retained_commit_ref).await?;
    let to_move: Vec<CommitSha> = request
        .to_move
        .iter()
        .map(|commit| commit.sha.clone())
        .collect();
    let before = request.before_commit.map(|commit| &commit.sha);
    let todo = reorder_todo(&commits, &to_move, before)?;
    let options = InteractiveRebaseOptions {
        action: InteractiveRebaseAction::Reorder,
        commit_message: None,
        commits,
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
