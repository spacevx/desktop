mod destination;

use std::path::Path;

use desktop_models::{BranchName, CloneOptions, CloneProgress};

use crate::{
    CLONE_STEPS, EnvironmentMap, Git, GitCommand, GitError, GitProgressParser,
    default_branch::get_default_branch,
    env_for_remote_operation,
    transfer_progress::{initial_step, step_for_event},
};

use destination::is_clone_path_sensitive;

const APPLICATION_NAME: &str = "GitHub Desktop";
const UNSUPPORTED_CLONE_PROTOCOLS: [&str; 2] = ["ext", "ext.exe"];
const ALLOWED_PROTOCOLS_VARIABLE: &str = "GIT_ALLOW_PROTOCOL";
const PROTOCOL_SEPARATOR: char = ':';

pub type CloneProgressCallback = Box<dyn FnMut(CloneProgress) + Send>;

#[derive(Clone, Copy, Debug)]
pub(crate) struct CloneRequest<'a> {
    pub(crate) url: &'a str,
    pub(crate) path: &'a Path,
    pub(crate) options: &'a CloneOptions,
}

fn unsupported_protocol(url: &str) -> Option<&'static str> {
    UNSUPPORTED_CLONE_PROTOCOLS
        .into_iter()
        .find(|protocol| url.starts_with(&format!("{protocol}::")))
}

fn validate(request: &CloneRequest<'_>) -> Result<(), GitError> {
    if let Some(protocol) = unsupported_protocol(request.url) {
        return Err(GitError::Refused(format!(
            "The \"{protocol}\" transport is not supported for cloning in {APPLICATION_NAME}."
        )));
    }
    if is_clone_path_sensitive(request.path) {
        return Err(GitError::Refused(format!(
            "The clone destination \"{}\" targets a sensitive system location. Cloning into this directory is not allowed.",
            request.path.display()
        )));
    }
    Ok(())
}

pub(crate) fn allowed_protocols(environment: &EnvironmentMap) -> Option<String> {
    let inherited = environment
        .get(ALLOWED_PROTOCOLS_VARIABLE)?
        .to_string_lossy();
    let supported: Vec<&str> = inherited
        .split(PROTOCOL_SEPARATOR)
        .filter(|protocol| !UNSUPPORTED_CLONE_PROTOCOLS.contains(protocol))
        .collect();
    Some(supported.join(&PROTOCOL_SEPARATOR.to_string()))
}

fn with_progress(
    command: GitCommand,
    path: &Path,
    mut callback: CloneProgressCallback,
) -> GitCommand {
    let title = format!("Cloning into {}", path.display());
    callback(CloneProgress {
        step: initial_step(&title),
    });
    command
        .arg("--progress")
        .on_progress(GitProgressParser::new(CLONE_STEPS), move |event| {
            callback(CloneProgress {
                step: step_for_event(&title, event),
            });
        })
}

async fn default_branch(git: &Git, options: &CloneOptions) -> Result<BranchName, GitError> {
    match &options.default_branch {
        Some(branch) => Ok(branch.clone()),
        None => get_default_branch(git).await,
    }
}

pub(crate) async fn clone_in_environment(
    git: &Git,
    environment: &EnvironmentMap,
    request: CloneRequest<'_>,
    progress: Option<CloneProgressCallback>,
) -> Result<(), GitError> {
    validate(&request)?;
    let mut command = GitCommand::new("clone", git.installation().root())
        .envs(env_for_remote_operation(git, request.url).await)
        .env("GIT_CLONE_PROTECTION_ACTIVE", "false");
    if let Some(protocols) = allowed_protocols(environment) {
        command = command.env(ALLOWED_PROTOCOLS_VARIABLE, protocols);
    }
    let default_branch = default_branch(git, request.options).await?;
    command = command.args([
        "-c".to_owned(),
        format!("init.defaultBranch={default_branch}"),
    ]);
    for protocol in UNSUPPORTED_CLONE_PROTOCOLS {
        command = command.args(["-c".to_owned(), format!("protocol.{protocol}.allow=never")]);
    }
    command = command.args(["clone", "--recursive"]);
    if let Some(callback) = progress {
        command = with_progress(command, request.path, callback);
    }
    if let Some(branch) = &request.options.branch {
        command = command.arg("-b").arg(branch);
    }
    if let Some(account) = &request.options.fallback_account {
        command = command.fallback_account(account.clone());
    }
    let command = command.arg("--").arg(request.url).arg(request.path);
    git.run(command).await.map(drop)
}

pub async fn clone(
    git: &Git,
    url: &str,
    path: &Path,
    options: &CloneOptions,
    progress: Option<CloneProgressCallback>,
) -> Result<(), GitError> {
    let request = CloneRequest { url, path, options };
    clone_in_environment(git, &EnvironmentMap::from_process(), request, progress).await
}

#[cfg(test)]
mod tests;
