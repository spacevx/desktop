use std::path::PathBuf;

use desktop_git::{GitError, WorktreeRemoval};
use desktop_models::{Branch, WorktreeEntry};

use crate::{StateError, UncommittedChangesStrategy};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorktreePresence {
    #[default]
    OnDisk,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeferredCheckout {
    pub branch: Branch,
    pub strategy: Option<UncommittedChangesStrategy>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeleteWorktreeOptions {
    pub removal: WorktreeRemoval,
    pub presence: WorktreePresence,
    pub checkout: Option<DeferredCheckout>,
}

impl DeleteWorktreeOptions {
    #[must_use]
    pub fn forced(&self) -> Self {
        Self {
            removal: WorktreeRemoval::Force,
            ..self.clone()
        }
    }

    pub const fn is_missing(&self) -> bool {
        matches!(self.presence, WorktreePresence::Missing)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorktreeFailure {
    Terminal(String),
    Message(String),
}

impl WorktreeFailure {
    pub fn text(&self) -> &str {
        match self {
            Self::Terminal(text) | Self::Message(text) => text,
        }
    }
}

impl From<&StateError> for WorktreeFailure {
    fn from(error: &StateError) -> Self {
        let raw = match error {
            StateError::Git(GitError::Command(failure)) if failure.is_raw_message => {
                Some(failure.message.clone())
            }
            StateError::Git(_)
            | StateError::Storage(_)
            | StateError::Model(_)
            | StateError::Message(_) => None,
        };
        raw.map_or_else(|| Self::Message(error.to_string()), Self::Terminal)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorktreePopup {
    Add {
        initial_branch_name: Option<String>,
    },
    Rename {
        path: PathBuf,
    },
    Delete {
        path: PathBuf,
        options: DeleteWorktreeOptions,
    },
    DeleteFailed {
        path: PathBuf,
        options: DeleteWorktreeOptions,
        failure: WorktreeFailure,
        original: Option<Box<WorktreeEntry>>,
    },
}

impl WorktreePopup {
    pub const fn is_deletion(&self) -> bool {
        matches!(self, Self::Delete { .. } | Self::DeleteFailed { .. })
    }
}
