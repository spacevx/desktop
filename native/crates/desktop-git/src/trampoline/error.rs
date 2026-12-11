use std::io;

use thiserror::Error;

use crate::GitError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TrampolineRequestError {
    #[error("the number of parameters is not a valid count")]
    InvalidParameterCount,
    #[error("the number of environment variables is not a valid count")]
    InvalidEnvironmentVariableCount,
    #[error("the request announces more values than allowed")]
    TooManyValues,
    #[error("the request is larger than allowed")]
    TooLarge,
    #[error("an environment variable is not in the NAME=value format")]
    MalformedEnvironmentVariable,
    #[error("received a value after the end of the request")]
    AlreadyFinished,
    #[error("the request is not complete")]
    Unfinished,
    #[error("the command identifier is missing")]
    MissingIdentifier,
    #[error("the command identifier is not supported")]
    UnsupportedIdentifier,
    #[error("the trampoline token is missing")]
    MissingToken,
    #[error("the client disconnected before the end of the request")]
    Disconnected,
    #[error("the client did not send its request in time")]
    TimedOut,
}

#[derive(Debug, Error)]
pub enum TrampolineError {
    #[error("{context}: {source}")]
    Io {
        context: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("invalid trampoline request: {0}")]
    Request(#[from] TrampolineRequestError),
    #[error("invalid credential: {0}")]
    Credential(String),
    #[error("credential storage failed: {0}")]
    Store(String),
    #[error(transparent)]
    Git(#[from] GitError),
}
