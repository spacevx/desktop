use std::ffi::OsStr;

use desktop_models::{
    Branch, BranchKind, CheckoutProgress, CommitOneLine, ManualConflictResolution, ProgressStep,
    Remote, Repository, WorkingDirectoryFileChange,
};

use crate::{
    AUTHENTICATION_ERRORS, CHECKOUT_STEPS, FileProtocol, Git, GitCommand, GitError,
    GitProgressEvent, GitProgressParser, SubmoduleProgress, SubmoduleUpdate,
    env_for_remote_operation, fallback_url_for_proxy_resolve, shared_callback::SharedCallback,
    update_submodules_after_operation,
};

const CHECKOUT_STEP_WEIGHT: f64 = 0.9;
const LITERAL_PATHSPECS: &str = "--literal-pathspecs";

pub type CheckoutProgressCallback = Box<dyn FnMut(CheckoutProgress) + Send>;

#[derive(Default)]
pub struct CheckoutOptions<'a> {
    pub current_remote: Option<&'a Remote>,
    pub progress: Option<CheckoutProgressCallback>,
    pub file_protocol: FileProtocol,
}

impl<'a> CheckoutOptions<'a> {
    #[must_use]
    pub const fn with_current_remote(mut self, remote: &'a Remote) -> Self {
        self.current_remote = Some(remote);
        self
    }

    #[must_use]
    pub fn on_progress(mut self, callback: impl FnMut(CheckoutProgress) + Send + 'static) -> Self {
        self.progress = Some(Box::new(callback));
        self
    }

    #[must_use]
    pub const fn with_file_protocol(mut self, file_protocol: FileProtocol) -> Self {
        self.file_protocol = file_protocol;
        self
    }
}

struct Operation {
    name: &'static str,
    title: String,
    target: String,
    initial_description: Option<&'static str>,
    arguments: Vec<String>,
}

#[derive(Clone)]
struct Reporter {
    title: String,
    target: String,
    callback: SharedCallback<CheckoutProgress>,
}

impl Reporter {
    fn report(&self, step: ProgressStep) {
        self.callback.call(CheckoutProgress {
            step,
            target: self.target.clone(),
        });
    }

    fn report_checkout(&self, value: f64, description: &str) {
        let step = ProgressStep {
            value,
            title: Some(self.title.clone()),
            description: Some(description.to_owned()),
        };
        self.report(step.clamped(0.0, CHECKOUT_STEP_WEIGHT));
    }

    fn into_submodule_progress(self) -> SubmoduleProgress {
        SubmoduleProgress {
            title: self.title.clone(),
            listener: Box::new(move |step| self.report(step.clamped(CHECKOUT_STEP_WEIGHT, 1.0))),
        }
    }
}

fn with_progress(command: GitCommand, reporter: Reporter) -> GitCommand {
    let parser = GitProgressParser::new(CHECKOUT_STEPS);
    command.on_progress(parser, move |event| match event {
        GitProgressEvent::Progress { percent, details } => {
            reporter.report_checkout(percent, &details.text);
        }
        GitProgressEvent::Context { .. } => {}
    })
}

async fn run(
    git: &Git,
    repository: &Repository,
    operation: Operation,
    options: CheckoutOptions<'_>,
) -> Result<(), GitError> {
    let reporter = options.progress.map(|callback| Reporter {
        title: operation.title,
        target: operation.target,
        callback: SharedCallback::new(callback),
    });
    let remote_url = fallback_url_for_proxy_resolve(repository, options.current_remote);
    let mut command = GitCommand::new(operation.name, &repository.path)
        .arg("checkout")
        .args(reporter.as_ref().map(|_| "--progress"))
        .args(operation.arguments)
        .envs(env_for_remote_operation(git, &remote_url).await)
        .expected_errors(&AUTHENTICATION_ERRORS);
    if let Some(reporter) = &reporter {
        let description = operation.initial_description.unwrap_or(&reporter.title);
        reporter.report_checkout(0.0, description);
        command = with_progress(command, reporter.clone());
    }
    git.run(command).await?;

    let update = SubmoduleUpdate {
        remote: options.current_remote,
        progress: reporter.map(Reporter::into_submodule_progress),
        file_protocol: options.file_protocol,
    };
    update_submodules_after_operation(git, repository, update).await
}

fn branch_arguments(branch: &Branch) -> Vec<String> {
    let arguments = match branch.kind {
        BranchKind::Remote => vec![
            "-b",
            branch.name_without_remote(),
            "--end-of-options",
            branch.reference.as_str(),
            "--",
        ],
        BranchKind::Local => vec!["--end-of-options", branch.name.as_str(), "--"],
    };
    arguments.into_iter().map(str::to_owned).collect()
}

pub async fn checkout_branch(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    options: CheckoutOptions<'_>,
) -> Result<(), GitError> {
    let operation = Operation {
        name: "checkoutBranch",
        title: format!("Checking out branch {}", branch.name),
        target: branch.name.to_string(),
        initial_description: Some("Switching to branch"),
        arguments: branch_arguments(branch),
    };
    run(git, repository, operation, options).await
}

pub async fn checkout_commit(
    git: &Git,
    repository: &Repository,
    commit: &CommitOneLine,
    options: CheckoutOptions<'_>,
) -> Result<(), GitError> {
    let operation = Operation {
        name: "checkoutCommit",
        title: "Checking out commit".to_owned(),
        target: commit.sha.short().to_owned(),
        initial_description: None,
        arguments: vec![commit.sha.to_string()],
    };
    run(git, repository, operation, options).await
}

pub async fn checkout_paths<P: AsRef<OsStr>>(
    git: &Git,
    repository: &Repository,
    paths: &[P],
) -> Result<(), GitError> {
    let command = GitCommand::new("checkoutPaths", &repository.path)
        .args([LITERAL_PATHSPECS, "checkout", "HEAD", "--"])
        .args(paths);
    git.run(command).await.map(drop)
}

pub async fn checkout_conflicted_file(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
    resolution: ManualConflictResolution,
) -> Result<(), GitError> {
    let side = format!("--{}", resolution.as_str());
    let command = GitCommand::new("checkoutConflictedFile", &repository.path).args([
        LITERAL_PATHSPECS,
        "checkout",
        side.as_str(),
        "--",
        file.path.as_str(),
    ]);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
