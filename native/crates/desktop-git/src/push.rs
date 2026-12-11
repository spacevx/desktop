use desktop_models::{Branch, BranchName, PushProgress, Remote, Repository};

use crate::{
    Git, GitCommand, GitError, GitProgressParser, HookCallbacks, PUSH_STEPS,
    env_for_remote_operation,
    pull::HookVerification,
    run_with_hooks,
    transfer_progress::{initial_step, step_for_event},
};

const PRE_PUSH_HOOK: &str = "pre-push";

pub type PushProgressCallback = Box<dyn FnMut(PushProgress) + Send>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ForcePush {
    #[default]
    Never,
    WithLease,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PushOptions {
    pub force: ForcePush,
    pub branch: Option<Branch>,
    pub hook_verification: HookVerification,
    pub hooks: HookCallbacks,
}

#[derive(Clone, Copy, Debug)]
pub struct PushTarget<'a> {
    pub remote: &'a Remote,
    pub local_branch: &'a BranchName,
    pub remote_branch: Option<&'a BranchName>,
    pub tags: &'a [String],
}

impl PushTarget<'_> {
    const fn mode_argument(&self, options: &PushOptions) -> Option<&'static str> {
        match (self.remote_branch, options.force) {
            (None, _) => Some("--set-upstream"),
            (Some(_), ForcePush::WithLease) => Some("--force-with-lease"),
            (Some(_), ForcePush::Never) => None,
        }
    }

    fn refspec(&self) -> String {
        self.remote_branch.map_or_else(
            || self.local_branch.to_string(),
            |remote_branch| format!("{}:{remote_branch}", self.local_branch),
        )
    }
}

fn with_progress(
    command: GitCommand,
    target: &PushTarget<'_>,
    mut callback: PushProgressCallback,
) -> GitCommand {
    let title = format!("Pushing to {}", target.remote.name);
    let remote = target.remote.name.to_string();
    let branch = target.local_branch.to_string();
    callback(PushProgress {
        step: initial_step(&title),
        remote: remote.clone(),
        branch: branch.clone(),
    });
    command
        .arg("--progress")
        .on_progress(GitProgressParser::new(PUSH_STEPS), move |event| {
            callback(PushProgress {
                step: step_for_event(&title, event),
                remote: remote.clone(),
                branch: branch.clone(),
            });
        })
}

pub async fn push(
    git: &Git,
    repository: &Repository,
    target: &PushTarget<'_>,
    options: &PushOptions,
    progress: Option<PushProgressCallback>,
) -> Result<(), GitError> {
    let mut command = GitCommand::new("push", &repository.path)
        .arg("push")
        .args(target.mode_argument(options))
        .args(options.hook_verification.argument())
        .envs(env_for_remote_operation(git, &target.remote.url).await);
    if let Some(callback) = progress {
        command = with_progress(command, target, callback);
    }
    let command = command
        .arg("--")
        .arg(&target.remote.name)
        .arg(target.refspec())
        .args(target.tags);
    run_with_hooks(git, command, &[PRE_PUSH_HOOK], &options.hooks)
        .await
        .map(drop)
}

#[cfg(test)]
mod tests;
