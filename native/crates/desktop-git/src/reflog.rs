use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use desktop_models::{BranchName, Repository};
use regex::Regex;

use crate::{Git, GitCommand, GitError};

const UNBORN_EXIT_CODE: i32 = 128;
const REFLOG_ENTRY_LIMIT: &str = "2500";
const RENAMED_OPERATION: &str = "renamed";

static RECENT_CHECKOUT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^.*? (renamed|checkout)(?:: moving from|\s*) (?:refs/heads/|\s*)(.*?) to (?:refs/heads/|\s*)(.*?)$",
    )
    .ok()
});

static BRANCH_CHECKOUT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9]{40}\sHEAD@\{(.*)\}\scheckout: moving from\s.*\sto\s(.*)$").ok()
});

static NO_COMMITS_ON_BRANCH: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new("fatal: your current branch '.*' does not have any commits yet").ok()
});

pub(crate) fn parse_recent_branches(output: &str, limit: usize) -> Vec<String> {
    let Some(pattern) = RECENT_CHECKOUT.as_ref() else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    let mut excluded: HashSet<&str> = HashSet::new();
    for line in output.split('\n') {
        if let Some(captures) = pattern.captures(line)
            && let (Some(operation), Some(previous), Some(name)) =
                (captures.get(1), captures.get(2), captures.get(3))
        {
            if operation.as_str() == RENAMED_OPERATION {
                excluded.insert(previous.as_str());
            }
            let name = name.as_str();
            if !excluded.contains(name) && !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
        if names.len() == limit {
            break;
        }
    }
    names
}

pub async fn get_recent_branches(
    git: &Git,
    repository: &Repository,
    limit: usize,
) -> Result<Vec<BranchName>, GitError> {
    let command = GitCommand::new("getRecentBranches", &repository.path)
        .args([
            "log",
            "-g",
            "--no-abbrev-commit",
            "--pretty=oneline",
            "HEAD",
            "-n",
            REFLOG_ENTRY_LIMIT,
            "--",
        ])
        .success_exit_codes(&[0, UNBORN_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code == UNBORN_EXIT_CODE {
        return Ok(Vec::new());
    }
    Ok(parse_recent_branches(&output.stdout_text(), limit)
        .iter()
        .filter_map(|name| BranchName::new(name).ok())
        .collect())
}

fn unix_seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

pub(crate) fn parse_branch_checkouts(output: &str) -> HashMap<BranchName, SystemTime> {
    let mut checkouts = HashMap::new();
    let Some(pattern) = BRANCH_CHECKOUT.as_ref() else {
        return checkouts;
    };
    for line in output.split('\n') {
        let Some(captures) = pattern.captures(line) else {
            continue;
        };
        let (Some(timestamp), Some(name)) = (captures.get(1), captures.get(2)) else {
            continue;
        };
        let Ok(seconds) = timestamp.as_str().parse::<u64>() else {
            continue;
        };
        let Ok(name) = BranchName::new(name.as_str()) else {
            continue;
        };
        checkouts
            .entry(name)
            .or_insert_with(|| UNIX_EPOCH + Duration::from_secs(seconds));
    }
    checkouts
}

pub async fn get_branch_checkouts(
    git: &Git,
    repository: &Repository,
    after: SystemTime,
) -> Result<HashMap<BranchName, SystemTime>, GitError> {
    let command = GitCommand::new("getCheckoutsAfterDate", &repository.path)
        .args([
            "reflog".to_owned(),
            "--date=unix".to_owned(),
            format!("--after={}", unix_seconds(after)),
            "--pretty=%H %gd %gs".to_owned(),
            "--grep-reflog=checkout: moving from .* to .*$".to_owned(),
            "--".to_owned(),
        ])
        .success_exit_codes(&[0, UNBORN_EXIT_CODE]);
    let output = git.run(command).await?;
    let is_unborn = output.exit_code == UNBORN_EXIT_CODE
        && NO_COMMITS_ON_BRANCH
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(&output.stderr_text()));
    if is_unborn {
        return Ok(HashMap::new());
    }
    Ok(parse_branch_checkouts(&output.stdout_text()))
}

#[cfg(test)]
mod tests;
