use desktop_models::{BranchName, Remote, RemoteName, Repository};

use crate::{
    Git, GitCommand, GitError, GitErrorKind, env_for_remote_operation, fetch::TaskOrigin,
    get_symbolic_ref,
};

const NO_MATCH_EXIT_CODE: i32 = 1;
const MISSING_REMOTE_EXIT_CODE: i32 = 2;
const FATAL_EXIT_CODE: i32 = 128;
const REMOTE_URL_KEYS: &str = r"^remote\..+\.url$";
const REMOTE_KEY_PREFIX: &str = "remote.";
const URL_KEY_SUFFIX: &str = ".url";
const KEY_VALUE_SEPARATOR: char = '\n';
const OUTPUT_TERMINATOR: char = '\n';
const MISSING_URL_VALUE: &str = "Remote URL configuration is missing a value";

fn without_terminator(output: &str) -> &str {
    output.strip_suffix(OUTPUT_TERMINATOR).unwrap_or(output)
}

fn configured_remote_names(output: &str) -> Result<Vec<String>, GitError> {
    let mut entries: Vec<&str> = output.split('\0').collect();
    entries.pop();
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let (key, url) = entry
            .split_once(KEY_VALUE_SEPARATOR)
            .ok_or_else(|| GitError::unexpected("getRemotes", MISSING_URL_VALUE))?;
        let name = key
            .strip_prefix(REMOTE_KEY_PREFIX)
            .and_then(|key| key.strip_suffix(URL_KEY_SUFFIX))
            .ok_or_else(|| GitError::unexpected("getRemotes", format!("unexpected key {key}")))?;
        names.retain(|existing| existing != name);
        if !url.is_empty() {
            names.push(name.to_owned());
        }
    }
    names.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    Ok(names)
}

async fn fetch_url(
    git: &Git,
    repository: &Repository,
    name: &RemoteName,
) -> Result<String, GitError> {
    let command = GitCommand::new("getRemotes", &repository.path)
        .args([
            "-c",
            "transfer.credentialsInUrl=allow",
            "ls-remote",
            "--get-url",
            "--",
        ])
        .arg(name);
    let output = git.run(command).await?;
    Ok(without_terminator(&output.stdout_text()).to_owned())
}

pub async fn get_remotes(git: &Git, repository: &Repository) -> Result<Vec<Remote>, GitError> {
    let probe = GitCommand::new("getRemotes", &repository.path)
        .args(["rev-parse", "--git-dir"])
        .expected_errors(&[GitErrorKind::NotAGitRepository]);
    if git.run(probe).await?.error == Some(GitErrorKind::NotAGitRepository) {
        return Ok(Vec::new());
    }

    let config = GitCommand::new("getRemotes", &repository.path)
        .args(["config", "--null", "--get-regexp", REMOTE_URL_KEYS])
        .success_exit_codes(&[0, NO_MATCH_EXIT_CODE]);
    let output = git.run(config).await?;

    let mut remotes = Vec::new();
    for name in configured_remote_names(&output.stdout_text())? {
        let Ok(name) = RemoteName::new(&name) else {
            log::warn!("ignoring the remote {name:?}: its name is not a valid remote name");
            continue;
        };
        let url = fetch_url(git, repository, &name).await?;
        remotes.push(Remote { name, url });
    }
    Ok(remotes)
}

pub async fn add_remote(
    git: &Git,
    repository: &Repository,
    name: &RemoteName,
    url: &str,
) -> Result<Remote, GitError> {
    let command = GitCommand::new("addRemote", &repository.path)
        .args(["remote", "add", "--"])
        .arg(name)
        .arg(url);
    git.run(command).await?;
    Ok(Remote {
        name: name.clone(),
        url: url.to_owned(),
    })
}

pub async fn remove_remote(
    git: &Git,
    repository: &Repository,
    name: &RemoteName,
) -> Result<(), GitError> {
    let command = GitCommand::new("removeRemote", &repository.path)
        .args(["remote", "remove", "--"])
        .arg(name)
        .success_exit_codes(&[0, MISSING_REMOTE_EXIT_CODE, FATAL_EXIT_CODE]);
    git.run(command).await.map(drop)
}

pub async fn set_remote_url(
    git: &Git,
    repository: &Repository,
    name: &RemoteName,
    url: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("setRemoteURL", &repository.path)
        .args(["remote", "set-url", "--"])
        .arg(name)
        .arg(url);
    git.run(command).await.map(drop)
}

pub async fn get_remote_url(
    git: &Git,
    repository: &Repository,
    name: &RemoteName,
) -> Result<Option<String>, GitError> {
    let command = GitCommand::new("getRemoteURL", &repository.path)
        .args(["remote", "get-url", "--"])
        .arg(name)
        .success_exit_codes(&[0, MISSING_REMOTE_EXIT_CODE])
        .expected_errors(&[GitErrorKind::NotAGitRepository]);
    let output = git.run(command).await?;
    Ok((output.exit_code == 0).then(|| without_terminator(&output.stdout_text()).to_owned()))
}

pub async fn update_remote_head(
    git: &Git,
    repository: &Repository,
    remote: &Remote,
    origin: TaskOrigin,
) -> Result<(), GitError> {
    let command = GitCommand::new("updateRemoteHEAD", &repository.path)
        .args(["remote", "set-head", "-a", "--"])
        .arg(&remote.name)
        .success_exit_codes(&[0, NO_MATCH_EXIT_CODE, FATAL_EXIT_CODE])
        .envs(env_for_remote_operation(git, &remote.url).await);
    git.run(origin.apply(command)).await.map(drop)
}

pub async fn get_remote_head(
    git: &Git,
    repository: &Repository,
    remote: &RemoteName,
) -> Result<Option<BranchName>, GitError> {
    let namespace = format!("refs/remotes/{remote}/");
    let reference = get_symbolic_ref(git, repository, &format!("{namespace}HEAD")).await?;
    Ok(reference
        .as_deref()
        .and_then(|reference| reference.strip_prefix(&namespace))
        .and_then(|branch| BranchName::new(branch).ok()))
}

#[cfg(test)]
mod tests;
