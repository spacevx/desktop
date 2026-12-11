use desktop_models::{FetchProgress, Remote, Repository, TrackingBranch};

use crate::{
    FETCH_STEPS, Git, GitCommand, GitError, GitProgressParser, env_for_remote_operation,
    transfer_progress::{initial_step, is_ref_update_output, step_for_event},
};

const PARTIAL_UPDATE_EXIT_CODE: i32 = 1;
const FATAL_EXIT_CODE: i32 = 128;

pub type FetchProgressCallback = Box<dyn FnMut(FetchProgress) + Send>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TaskOrigin {
    #[default]
    UserInitiated,
    Background,
}

impl TaskOrigin {
    pub(crate) fn apply(self, command: GitCommand) -> GitCommand {
        match self {
            Self::UserInitiated => command,
            Self::Background => command.background(),
        }
    }
}

fn with_progress(
    command: GitCommand,
    remote: &Remote,
    mut callback: FetchProgressCallback,
) -> GitCommand {
    let title = format!("Fetching {}", remote.name);
    let remote = remote.name.to_string();
    callback(FetchProgress {
        step: initial_step(&title),
        remote: remote.clone(),
    });
    command
        .arg("--progress")
        .on_progress(GitProgressParser::new(FETCH_STEPS), move |event| {
            if is_ref_update_output(&event) {
                return;
            }
            callback(FetchProgress {
                step: step_for_event(&title, event),
                remote: remote.clone(),
            });
        })
}

pub async fn fetch(
    git: &Git,
    repository: &Repository,
    remote: &Remote,
    progress: Option<FetchProgressCallback>,
    origin: TaskOrigin,
) -> Result<(), GitError> {
    let mut command = GitCommand::new("fetch", &repository.path)
        .arg("fetch")
        .success_exit_codes(&[0])
        .envs(env_for_remote_operation(git, &remote.url).await);
    command = origin.apply(command);
    if let Some(callback) = progress {
        command = with_progress(command, remote, callback);
    }
    let command = command
        .args(["--prune", "--recurse-submodules=on-demand", "--"])
        .arg(&remote.name);
    git.run(command).await.map(drop)
}

pub async fn fetch_refspec(
    git: &Git,
    repository: &Repository,
    remote: &Remote,
    refspec: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("fetchRefspec", &repository.path)
        .args(["fetch", "--"])
        .arg(&remote.name)
        .arg(refspec)
        .success_exit_codes(&[0, FATAL_EXIT_CODE])
        .envs(env_for_remote_operation(git, &remote.url).await);
    git.run(command).await.map(drop)
}

pub async fn fast_forward_branches(
    git: &Git,
    repository: &Repository,
    branches: &[TrackingBranch],
) -> Result<(), GitError> {
    if branches.is_empty() {
        return Ok(());
    }
    let reference_pairs: Vec<String> = branches
        .iter()
        .map(|branch| format!("{}:{}", branch.upstream_reference, branch.reference))
        .collect();
    let command = GitCommand::new("fastForwardBranches", &repository.path)
        .args([
            "fetch",
            ".",
            "--show-forced-updates",
            "--no-write-fetch-head",
            "--stdin",
        ])
        .success_exit_codes(&[0, PARTIAL_UPDATE_EXIT_CODE])
        .env("GIT_REFLOG_ACTION", "pull")
        .stdin(reference_pairs.join("\n"));
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
