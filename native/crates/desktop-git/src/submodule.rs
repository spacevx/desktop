mod list;

use desktop_models::{ProgressStep, Remote, Repository};

pub use self::list::{SubmoduleEntry, list_submodules, reset_submodule_paths};

use crate::{
    AUTHENTICATION_ERRORS, Git, GitCommand, GitError, env_for_remote_operation,
    fallback_url_for_proxy_resolve, shared_callback::SharedCallback,
};

const SUBMODULE_PATH_PREFIX: &str = "Submodule path ";
const CHECKED_OUT_MARKER: &str = ": checked out ";
const CLONING_PREFIX: &str = "Cloning into ";
const EVENT_DECAY: f64 = 0.25;
const FILE_PROTOCOL_ARGUMENTS: [&str; 2] = ["-c", "protocol.file.allow=always"];

pub type ProgressStepListener = Box<dyn FnMut(ProgressStep) + Send>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileProtocol {
    #[default]
    Restricted,
    Allowed,
}

impl FileProtocol {
    const fn arguments(self) -> &'static [&'static str] {
        match self {
            Self::Restricted => &[],
            Self::Allowed => &FILE_PROTOCOL_ARGUMENTS,
        }
    }
}

pub struct SubmoduleProgress {
    pub title: String,
    pub listener: ProgressStepListener,
}

#[derive(Default)]
pub struct SubmoduleUpdate<'a> {
    pub remote: Option<&'a Remote>,
    pub progress: Option<SubmoduleProgress>,
    pub file_protocol: FileProtocol,
}

#[derive(Clone)]
struct Reporter {
    title: String,
    listener: SharedCallback<ProgressStep>,
}

impl Reporter {
    fn report(&self, value: f64, description: impl Into<String>) {
        self.listener.call(ProgressStep {
            value,
            title: Some(self.title.clone()),
            description: Some(description.into()),
        });
    }
}

fn is_submodule_event(line: &str) -> bool {
    let is_checkout = line
        .strip_prefix(SUBMODULE_PATH_PREFIX)
        .is_some_and(|rest| {
            rest.match_indices(CHECKED_OUT_MARKER)
                .any(|(index, _)| index > 0)
        });
    is_checkout || line.starts_with(CLONING_PREFIX)
}

fn with_progress(command: GitCommand, reporter: Reporter) -> GitCommand {
    let mut event_count = 0.0_f64;
    command.on_stderr_line(move |line| {
        if is_submodule_event(line) {
            event_count += 1.0;
        }
        let value = 1.0 - (-event_count * EVENT_DECAY).exp();
        reporter.report(value, format!("Updating submodules: {line}"));
    })
}

pub async fn update_submodules_after_operation(
    git: &Git,
    repository: &Repository,
    update: SubmoduleUpdate<'_>,
) -> Result<(), GitError> {
    let remote_url = fallback_url_for_proxy_resolve(repository, update.remote);
    let command = GitCommand::new("updateSubmodules", &repository.path)
        .args(update.file_protocol.arguments())
        .args(["submodule", "update", "--init", "--recursive"])
        .envs(env_for_remote_operation(git, &remote_url).await)
        .expected_errors(&AUTHENTICATION_ERRORS);
    let Some(progress) = update.progress else {
        return git.run(command).await.map(drop);
    };
    let reporter = Reporter {
        title: progress.title,
        listener: SharedCallback::new(progress.listener),
    };
    reporter.report(0.0, "Updating submodules");
    git.run(with_progress(command, reporter.clone())).await?;
    reporter.report(1.0, "Submodules updated");
    Ok(())
}

#[cfg(test)]
mod tests;
