use desktop_models::{CommittedFileChange, Repository, WorkingDirectoryFileChange};

use crate::{
    Git, GitCommand, GitError, GitErrorKind, changeset::parse_raw_log_with_numstat,
    delimiter_parser::LogFormat, update_index::stage_files,
};

pub const DESKTOP_STASH_ENTRY_MARKER: &str = "!!GitHub_Desktop";

const NO_STASH_EXIT_CODE: i32 = 128;
const PARTIAL_SUCCESS_EXIT_CODE: i32 = 1;
const NO_LOCAL_CHANGES: &str = "No local changes to save\n";
const ERROR_PREFIX: &str = "error: ";
const PARENT_SEPARATOR: char = ' ';
const STASH_FORMAT: LogFormat<5> = LogFormat::new(["%gD", "%H", "%gs", "%T", "%P"]);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StashEntry {
    pub name: String,
    pub stash_sha: String,
    pub branch_name: String,
    pub tree: String,
    pub parents: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StashResult {
    pub desktop_entries: Vec<StashEntry>,
    pub stash_entry_count: usize,
}

pub fn create_desktop_stash_message(branch_name: &str) -> String {
    format!("{DESKTOP_STASH_ENTRY_MARKER}<{branch_name}>")
}

fn branch_from_message(message: &str) -> Option<&str> {
    let inner = message.strip_suffix('>')?;
    inner
        .match_indices(DESKTOP_STASH_ENTRY_MARKER)
        .find_map(|(start, marker)| {
            inner
                .get(start + marker.len()..)?
                .strip_prefix('<')
                .filter(|branch| !branch.is_empty())
        })
}

fn parse_stashes(stdout: &str) -> StashResult {
    let records = STASH_FORMAT.parse(stdout);
    let desktop_entries = records
        .iter()
        .filter_map(|[name, stash_sha, message, tree, parents]| {
            let branch_name = branch_from_message(message)?;
            Some(StashEntry {
                name: (*name).to_owned(),
                stash_sha: (*stash_sha).to_owned(),
                branch_name: branch_name.to_owned(),
                tree: (*tree).to_owned(),
                parents: parents
                    .split(PARENT_SEPARATOR)
                    .filter(|parent| !parent.is_empty())
                    .map(str::to_owned)
                    .collect(),
            })
        })
        .collect();
    StashResult {
        desktop_entries,
        stash_entry_count: records.len().saturating_sub(1),
    }
}

pub async fn get_stashes(git: &Git, repository: &Repository) -> Result<StashResult, GitError> {
    let command = GitCommand::new("getStashEntries", &repository.path)
        .args(["log", "-g"])
        .args(STASH_FORMAT.arguments())
        .args(["refs/stash", "--"])
        .success_exit_codes(&[0, NO_STASH_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code == NO_STASH_EXIT_CODE {
        return Ok(StashResult::default());
    }
    Ok(parse_stashes(&output.stdout_text()))
}

pub async fn get_last_desktop_stash_entry_for_branch(
    git: &Git,
    repository: &Repository,
    branch_name: &str,
) -> Result<Option<StashEntry>, GitError> {
    let stashes = get_stashes(git, repository).await?;
    Ok(stashes
        .desktop_entries
        .into_iter()
        .find(|entry| entry.branch_name == branch_name))
}

async fn get_stash_entry_matching_sha(
    git: &Git,
    repository: &Repository,
    stash_sha: &str,
) -> Result<Option<StashEntry>, GitError> {
    let stashes = get_stashes(git, repository).await?;
    Ok(stashes
        .desktop_entries
        .into_iter()
        .find(|entry| entry.stash_sha == stash_sha))
}

fn has_error_line(failure_stderr: &str) -> bool {
    failure_stderr
        .lines()
        .any(|line| line.starts_with(ERROR_PREFIX))
}

fn created_despite_exit_code(error: &GitError) -> bool {
    error.failure().is_some_and(|failure| {
        failure.output.exit_code == PARTIAL_SUCCESS_EXIT_CODE
            && !has_error_line(&failure.output.stderr_text())
    })
}

pub async fn create_desktop_stash_entry(
    git: &Git,
    repository: &Repository,
    branch_name: &str,
    untracked_files_to_stage: &[WorkingDirectoryFileChange],
) -> Result<bool, GitError> {
    let fully_selected: Vec<WorkingDirectoryFileChange> = untracked_files_to_stage
        .iter()
        .map(|file| file.with_include_all(true))
        .collect();
    stage_files(git, repository, &fully_selected).await?;

    let message = create_desktop_stash_message(branch_name);
    let command = GitCommand::new("createStashEntry", &repository.path).args([
        "stash",
        "push",
        "-m",
        message.as_str(),
    ]);
    let stdout = match git.run(command).await {
        Ok(output) => output.stdout_text().into_owned(),
        Err(error) if created_despite_exit_code(&error) => {
            log::info!(
                "[createDesktopStashEntry] a stash was created but Git reported exit code 1"
            );
            error.failure().map_or_else(String::new, |failure| {
                failure.output.stdout_text().into_owned()
            })
        }
        Err(error) => return Err(error),
    };
    Ok(stdout != NO_LOCAL_CHANGES)
}

pub async fn drop_desktop_stash_entry(
    git: &Git,
    repository: &Repository,
    stash_sha: &str,
) -> Result<(), GitError> {
    let Some(entry) = get_stash_entry_matching_sha(git, repository, stash_sha).await? else {
        return Ok(());
    };
    let command = GitCommand::new("dropStashEntry", &repository.path).args([
        "stash",
        "drop",
        entry.name.as_str(),
    ]);
    git.run(command).await.map(drop)
}

fn popped_with_conflicts(error: &GitError) -> bool {
    error.failure().is_some_and(|failure| {
        failure.output.exit_code == PARTIAL_SUCCESS_EXIT_CODE && failure.output.stderr.is_empty()
    })
}

pub async fn pop_stash_entry(
    git: &Git,
    repository: &Repository,
    stash_sha: &str,
) -> Result<(), GitError> {
    let Some(entry) = get_stash_entry_matching_sha(git, repository, stash_sha).await? else {
        return Ok(());
    };
    let command = GitCommand::new("popStashEntry", &repository.path)
        .args(["stash", "pop", "--quiet", entry.name.as_str()])
        .expected_errors(&[GitErrorKind::MergeConflicts]);
    match git.run(command).await {
        Ok(_) => Ok(()),
        Err(error) if popped_with_conflicts(&error) => {
            log::info!("[popStashEntry] a stash was popped but Git reported exit code 1");
            drop_desktop_stash_entry(git, repository, stash_sha).await
        }
        Err(error) => Err(error),
    }
}

pub async fn move_stash_entry(
    git: &Git,
    repository: &Repository,
    entry: &StashEntry,
    branch_name: &str,
) -> Result<(), GitError> {
    let message = format!(
        "On {branch_name}: {}",
        create_desktop_stash_message(branch_name)
    );
    let parents = entry
        .parents
        .iter()
        .flat_map(|parent| ["-p", parent.as_str()]);
    let commit_tree = GitCommand::new("moveStashEntryToBranch", &repository.path)
        .arg("commit-tree")
        .args(parents)
        .args(["-m", message.as_str(), "--no-gpg-sign", entry.tree.as_str()]);
    let output = git.run(commit_tree).await?;
    let commit_id = output.stdout_text().trim().to_owned();
    let store = GitCommand::new("moveStashEntryToBranch", &repository.path).args([
        "stash",
        "store",
        "-m",
        message.as_str(),
        commit_id.as_str(),
    ]);
    git.run(store).await?;
    drop_desktop_stash_entry(git, repository, &entry.stash_sha).await
}

pub async fn get_stashed_files(
    git: &Git,
    repository: &Repository,
    stash_sha: &str,
) -> Result<Vec<CommittedFileChange>, GitError> {
    let command = GitCommand::new("getStashedFiles", &repository.path).args([
        "stash",
        "show",
        stash_sha,
        "--raw",
        "--numstat",
        "-z",
        "--format=format:",
        "--no-show-signature",
        "--",
    ]);
    let output = git.run(command).await?;
    let parent = format!("{stash_sha}^");
    Ok(parse_raw_log_with_numstat(&output.stdout_text(), stash_sha, &parent)?.files)
}

#[cfg(test)]
mod tests;
