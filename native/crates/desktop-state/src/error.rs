use desktop_git::GitError;
use desktop_models::ModelError;
use desktop_storage::StorageError;
use gpui_kit::SharedString;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StateError {
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("{0}")]
    Message(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorNotice {
    pub message: SharedString,
}

impl From<&StateError> for ErrorNotice {
    fn from(error: &StateError) -> Self {
        Self {
            message: error.to_string().into(),
        }
    }
}

impl From<StateError> for ErrorNotice {
    fn from(error: StateError) -> Self {
        Self::from(&error)
    }
}

impl From<GitError> for ErrorNotice {
    fn from(error: GitError) -> Self {
        Self::from(StateError::from(error))
    }
}
