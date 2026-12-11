use desktop_models::{PullProgress, Remote, Repository};

use crate::{
    ConfigScope, Git, GitCommand, GitError, GitProgressParser, PULL_STEPS,
    env_for_remote_operation, get_config_value,
    transfer_progress::{initial_step, is_ref_update_output, step_for_event},
};

const REBASE_BACKEND_ARGUMENTS: [&str; 2] = ["-c", "rebase.backend=merge"];
const FAST_FORWARD_SETTING_NAME: &str = "pull.ff";
const OPTION_PREFIX: char = '-';
const OPTION_LIKE_REMOTE_NAME: &str = "Cannot pull from a remote whose name starts with '-'.";

pub type PullProgressCallback = Box<dyn FnMut(PullProgress) + Send>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HookVerification {
    #[default]
    Run,
    Skip,
}

impl HookVerification {
    pub(crate) const fn argument(self) -> Option<&'static str> {
        match self {
            Self::Run => None,
            Self::Skip => Some("--no-verify"),
        }
    }
}

#[derive(Default)]
pub struct PullOptions {
    pub progress: Option<PullProgressCallback>,
    pub hook_verification: HookVerification,
}

fn with_progress(
    command: GitCommand,
    remote: &Remote,
    mut callback: PullProgressCallback,
) -> GitCommand {
    let title = format!("Pulling {}", remote.name);
    let remote = remote.name.to_string();
    callback(PullProgress {
        step: initial_step(&title),
        remote: remote.clone(),
    });
    command.on_progress(GitProgressParser::new(PULL_STEPS), move |event| {
        if is_ref_update_output(&event) {
            return;
        }
        callback(PullProgress {
            step: step_for_event(&title, event),
            remote: remote.clone(),
        });
    })
}

async fn default_divergent_branch_arguments(
    git: &Git,
    repository: &Repository,
) -> Option<&'static str> {
    let scope = ConfigScope::Repository(repository);
    match get_config_value(git, scope, FAST_FORWARD_SETTING_NAME).await {
        Ok(Some(_)) => None,
        Ok(None) => Some("--ff"),
        Err(error) => {
            log::error!("Couldn't read 'pull.ff' config: {error}");
            None
        }
    }
}

pub async fn pull(
    git: &Git,
    repository: &Repository,
    remote: &Remote,
    options: PullOptions,
) -> Result<(), GitError> {
    if remote.name.as_str().starts_with(OPTION_PREFIX) {
        return Err(GitError::Environment(OPTION_LIKE_REMOTE_NAME.to_owned()));
    }
    let mut command = GitCommand::new("pull", &repository.path)
        .envs(env_for_remote_operation(git, &remote.url).await);
    let progress_argument = options.progress.as_ref().map(|_| "--progress");
    if let Some(callback) = options.progress {
        command = with_progress(command, remote, callback);
    }
    let command = command
        .args(REBASE_BACKEND_ARGUMENTS)
        .arg("pull")
        .args(default_divergent_branch_arguments(git, repository).await)
        .arg("--recurse-submodules")
        .args(progress_argument)
        .args(options.hook_verification.argument())
        .arg("--")
        .arg(&remote.name);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
