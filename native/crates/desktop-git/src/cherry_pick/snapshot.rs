use std::path::Path;

use desktop_models::{CommitOneLine, CommitSha, MultiCommitOperationProgress, Repository};

use super::{CHERRY_PICK_HEAD, is_cherry_pick_head_found, progress::operation_progress};
use crate::{Git, GitError, get_commit, get_commits_in_range, git_dir, rev_range};

const SEQUENCER_DIRECTORY: &str = "sequencer";
const ABORT_SAFETY_FILE: &str = "abort-safety";
const HEAD_FILE: &str = "head";
const TODO_FILE: &str = "todo";
const PICK_PREFIX: &str = "pick ";

#[derive(Clone, Debug, PartialEq)]
pub struct CherryPickSnapshot {
    pub progress: MultiCommitOperationProgress,
    pub remaining_commits: Vec<CommitOneLine>,
    pub commits: Vec<CommitOneLine>,
    pub target_branch_undo_sha: Option<CommitSha>,
    pub cherry_picked_count: usize,
}

struct Sequencer {
    abort_safety: String,
    head: String,
    remaining: Vec<CommitOneLine>,
}

pub(crate) fn parse_todo(todo: &str) -> Vec<CommitOneLine> {
    todo.lines()
        .filter_map(|line| {
            let line = line.strip_prefix(PICK_PREFIX).unwrap_or(line);
            let (sha, summary) = line.split_once(' ')?;
            Some(CommitOneLine {
                sha: CommitSha::new(sha).ok()?,
                summary: summary.to_owned(),
            })
        })
        .collect()
}

async fn read_sequencer_file(repository: &Repository, name: &str) -> Option<String> {
    let text = git_dir::read_text(repository, Path::new(SEQUENCER_DIRECTORY).join(name))
        .await
        .ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

async fn read_sequencer(repository: &Repository) -> Option<Sequencer> {
    let abort_safety = read_sequencer_file(repository, ABORT_SAFETY_FILE).await?;
    let head = read_sequencer_file(repository, HEAD_FILE).await?;
    let todo = read_sequencer_file(repository, TODO_FILE).await?;
    let remaining = parse_todo(&todo);
    Some(Sequencer {
        abort_safety,
        head,
        remaining,
    })
}

async fn single_commit_snapshot(
    git: &Git,
    repository: &Repository,
) -> Result<Option<CherryPickSnapshot>, GitError> {
    if !is_cherry_pick_head_found(repository).await {
        return Ok(None);
    }
    let Ok(head) = git_dir::read_text(repository, CHERRY_PICK_HEAD).await else {
        return Ok(None);
    };
    let Some(commit) = get_commit(git, repository, head.trim()).await? else {
        return Ok(None);
    };
    let picked = CommitOneLine {
        sha: commit.sha.clone(),
        summary: commit.summary.clone(),
    };
    Ok(Some(CherryPickSnapshot {
        progress: operation_progress(1, 1, commit.summary.clone()),
        remaining_commits: Vec::new(),
        commits: vec![picked],
        target_branch_undo_sha: None,
        cherry_picked_count: 0,
    }))
}

pub async fn get_cherry_pick_snapshot(
    git: &Git,
    repository: &Repository,
) -> Result<Option<CherryPickSnapshot>, GitError> {
    if !is_cherry_pick_head_found(repository).await {
        return Ok(None);
    }
    let Some(sequencer) = read_sequencer(repository).await else {
        return single_commit_snapshot(git, repository).await;
    };
    let Some(next) = sequencer.remaining.first().cloned() else {
        return Ok(None);
    };
    let picked = if sequencer.abort_safety == sequencer.head {
        Vec::new()
    } else {
        let range = rev_range(&sequencer.head, &sequencer.abort_safety);
        match get_commits_in_range(git, repository, &range).await? {
            Some(picked) => picked,
            None => return Ok(None),
        }
    };
    let cherry_picked_count = picked.len();
    let mut commits = picked;
    commits.extend(sequencer.remaining.iter().cloned());
    let position = cherry_picked_count + 1;
    Ok(Some(CherryPickSnapshot {
        progress: operation_progress(position, commits.len(), next.summary),
        remaining_commits: sequencer.remaining,
        commits,
        target_branch_undo_sha: CommitSha::new(&sequencer.head).ok(),
        cherry_picked_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::parse_todo;

    #[test]
    fn reads_the_commits_left_in_the_sequencer() {
        let commits = parse_todo("pick 1a2b3c4 First feature\npick 5d6e7f8 Second one\nbad\n");
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].sha.as_str(), "1a2b3c4");
        assert_eq!(commits[0].summary, "First feature");
        assert_eq!(commits[1].summary, "Second one");
    }
}
