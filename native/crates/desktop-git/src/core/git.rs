use std::{
    ffi::{OsStr, OsString},
    sync::Arc,
};

use crate::{environment::SharedProxyResolver, hooks::HookInterception};

use super::{
    command::GitCommand,
    environment::EnvironmentMap,
    error::{CommandFailure, GitError},
    error_description::description_for_error,
    error_kind::GitErrorKind,
    execution::{ExecutionEnvironment, ExecutionOutcome, ExecutionRequest, ExecutionSession},
    installation::GitInstallation,
    output::GitOutput,
    process::{self, ProcessOutput, ProcessRequest},
};

const SEARCH_PATH_VARIABLE: &str = "PATH";
const EXEC_PATH_VARIABLE: &str = "GIT_EXEC_PATH";
const TERMINAL_VARIABLE: &str = "TERM";
const DUMB_TERMINAL: &str = "dumb";
const LOGGED_TERMINAL_CHARACTERS: usize = 1024;

#[derive(Clone)]
pub struct Git {
    installation: Arc<GitInstallation>,
    variables: Arc<Vec<(OsString, OsString)>>,
    execution_environment: Option<Arc<dyn ExecutionEnvironment>>,
    proxy_resolver: Option<SharedProxyResolver>,
    hook_interception: Option<Arc<HookInterception>>,
}

impl Git {
    pub fn new(installation: GitInstallation) -> Self {
        Self {
            installation: Arc::new(installation),
            variables: Arc::new(Vec::new()),
            execution_environment: None,
            proxy_resolver: None,
            hook_interception: None,
        }
    }

    #[must_use]
    pub fn with_variable(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        Arc::make_mut(&mut self.variables).push((key.into(), value.into()));
        self
    }

    #[must_use]
    pub fn with_execution_environment(
        mut self,
        environment: Arc<dyn ExecutionEnvironment>,
    ) -> Self {
        self.execution_environment = Some(environment);
        self
    }

    #[must_use]
    pub fn with_proxy_resolver(mut self, resolver: SharedProxyResolver) -> Self {
        self.proxy_resolver = Some(resolver);
        self
    }

    pub fn proxy_resolver(&self) -> Option<&SharedProxyResolver> {
        self.proxy_resolver.as_ref()
    }

    #[must_use]
    pub fn with_hook_interception(mut self, interception: Arc<HookInterception>) -> Self {
        self.hook_interception = Some(interception);
        self
    }

    pub fn hook_interception(&self) -> Option<&Arc<HookInterception>> {
        self.hook_interception.as_ref()
    }

    pub fn installation(&self) -> &GitInstallation {
        &self.installation
    }

    pub async fn run(&self, mut command: GitCommand) -> Result<GitOutput, GitError> {
        let mut environment = self.command_environment(&command);
        let session = self.begin_session(&command, &environment)?;
        self.complete_environment(&mut environment, session.as_deref());
        let binary = self.installation.binary();
        let request = ProcessRequest {
            binary: &binary,
            directory: &command.path,
            arguments: &command.arguments,
            environment: &environment,
            stdin: command.stdin.as_deref(),
            on_stderr_line: command.on_stderr_line.take(),
            on_output: command.on_output.take(),
        };
        let spawned = process::run(request).await;
        let result = spawned
            .map_err(|source| GitError::Spawn {
                name: command.name,
                source,
            })
            .and_then(|output| evaluate(&command, output));
        let Some(session) = session else {
            return result;
        };
        let outcome = outcome_of(&result);
        let result = result.map_err(|error| redescribe(error, session.as_ref()));
        session.finish(outcome).await;
        result
    }

    fn begin_session(
        &self,
        command: &GitCommand,
        environment: &EnvironmentMap,
    ) -> Result<Option<Box<dyn ExecutionSession>>, GitError> {
        self.execution_environment
            .as_ref()
            .map(|execution_environment| {
                execution_environment.begin(&ExecutionRequest {
                    name: command.name,
                    path: &command.path,
                    is_background_task: command.is_background_task,
                    environment,
                    fallback_account: command.fallback_account.as_ref(),
                })
            })
            .transpose()
    }

    pub(crate) fn command_environment(&self, command: &GitCommand) -> EnvironmentMap {
        let mut environment = EnvironmentMap::from_process();
        environment.set(TERMINAL_VARIABLE, DUMB_TERMINAL);
        for (key, value) in self.variables.iter() {
            environment.set(key, value);
        }
        for (key, value) in &command.variables {
            match value {
                Some(value) => environment.set(key, value),
                None => environment.remove(key),
            }
        }
        environment
    }

    fn complete_environment(
        &self,
        environment: &mut EnvironmentMap,
        session: Option<&dyn ExecutionSession>,
    ) {
        for (key, value) in session.map_or_default(ExecutionSession::variables) {
            environment.set(key, value);
        }
        let search_path = self.search_path(environment);
        environment.set(SEARCH_PATH_VARIABLE, search_path);
        if !environment.contains(EXEC_PATH_VARIABLE) {
            environment.set(EXEC_PATH_VARIABLE, self.installation.exec_path());
        }
    }

    fn search_path(&self, environment: &EnvironmentMap) -> OsString {
        let inherited = environment
            .get(SEARCH_PATH_VARIABLE)
            .unwrap_or(OsStr::new(""));
        let mut path = OsString::new();
        for directory in self.installation.search_path() {
            path.push(directory);
            path.push(";");
        }
        path.push(inherited);
        path
    }
}

fn redescribe(mut error: GitError, session: &dyn ExecutionSession) -> GitError {
    if let GitError::Command(failure) = &mut error
        && let Some(description) = session.failure_description(failure)
    {
        failure.output.error_description = Some(description.clone());
        failure.message = description;
        failure.is_raw_message = false;
    }
    error
}

fn outcome_of(result: &Result<GitOutput, GitError>) -> ExecutionOutcome {
    match result {
        Ok(output) => ExecutionOutcome {
            exit_code: Some(output.exit_code),
            error: output.error,
        },
        Err(error) => ExecutionOutcome {
            exit_code: error.failure().map(|failure| failure.output.exit_code),
            error: error.kind(),
        },
    }
}

fn evaluate(command: &GitCommand, process: ProcessOutput) -> Result<GitOutput, GitError> {
    let is_acceptable_exit_code = command.success_exit_codes.contains(&process.exit_code);
    let error = if is_acceptable_exit_code {
        None
    } else {
        GitErrorKind::parse(&String::from_utf8_lossy(&process.stderr))
            .or_else(|| GitErrorKind::parse(&String::from_utf8_lossy(&process.stdout)))
    };
    let error_description = error
        .and_then(|kind| description_for_error(kind, &String::from_utf8_lossy(&process.stderr)));
    let output = GitOutput {
        stdout: process.stdout,
        stderr: process.stderr,
        exit_code: process.exit_code,
        error,
        error_description,
        path: command.path.clone(),
    };
    let is_expected_error = error.is_some_and(|kind| command.expected_errors.contains(&kind));
    if is_acceptable_exit_code || is_expected_error {
        return Ok(output);
    }

    let arguments = command.display_arguments();
    log_failure(&output, &arguments, &process.terminal_output);
    Err(GitError::Command(Box::new(CommandFailure::new(
        output,
        arguments,
        &process.terminal_output,
    ))))
}

fn log_failure(output: &GitOutput, arguments: &[String], terminal_output: &str) {
    let skipped = terminal_output
        .chars()
        .count()
        .saturating_sub(LOGGED_TERMINAL_CHARACTERS);
    let tail: String = terminal_output.chars().skip(skipped).collect();
    let parsed = output.error.map_or_else(String::new, |kind| {
        format!(
            "\n(The error was parsed as {kind:?}: {})",
            output.error_description.as_deref().unwrap_or("null")
        )
    });
    log::error!(
        "`git {}` exited with an unexpected code: {}.\n{tail}{parsed}",
        arguments.join(" "),
        output.exit_code
    );
}
