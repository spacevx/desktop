use std::{io, path::PathBuf};

use desktop_models::ModelError;
use thiserror::Error;

use super::{error_kind::GitErrorKind, output::GitOutput};

#[derive(Debug)]
pub struct CommandFailure {
    pub output: GitOutput,
    pub arguments: Vec<String>,
    pub message: String,
    pub is_raw_message: bool,
}

impl CommandFailure {
    pub(crate) fn new(output: GitOutput, arguments: Vec<String>, terminal_output: &str) -> Self {
        let (message, is_raw_message) = if let Some(description) = &output.error_description {
            (description.clone(), false)
        } else if !terminal_output.is_empty() {
            (terminal_output.to_owned(), true)
        } else if !output.stderr.is_empty() {
            (output.stderr_text().into_owned(), true)
        } else if !output.stdout.is_empty() {
            (output.stdout_text().into_owned(), true)
        } else {
            (
                format!("Unknown error (exit code {})", output.exit_code),
                false,
            )
        };
        Self {
            output,
            arguments,
            message,
            is_raw_message,
        }
    }
}

#[derive(Debug, Error)]
pub enum GitError {
    #[error("the bundled Git was not found in {}", .0.display())]
    MissingInstallation(PathBuf),
    #[error("Failed to execute {name}: {source}")]
    Spawn {
        name: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("{}", .0.message)]
    Command(Box<CommandFailure>),
    #[error("{context}: {source}")]
    Io {
        context: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("unexpected output from {name}: {detail}")]
    UnexpectedOutput { name: &'static str, detail: String },
    #[error("could not prepare the Git environment: {0}")]
    Environment(String),
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Model(#[from] ModelError),
}

impl GitError {
    pub fn kind(&self) -> Option<GitErrorKind> {
        self.failure().and_then(|failure| failure.output.error)
    }

    pub fn failure(&self) -> Option<&CommandFailure> {
        if let Self::Command(failure) = self {
            Some(failure)
        } else {
            None
        }
    }

    pub fn is_kind(&self, kind: GitErrorKind) -> bool {
        self.kind() == Some(kind)
    }

    pub fn unexpected(name: &'static str, detail: impl Into<String>) -> Self {
        Self::UnexpectedOutput {
            name,
            detail: detail.into(),
        }
    }
}
