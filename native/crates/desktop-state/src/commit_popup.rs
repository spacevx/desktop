use desktop_models::{Commit, CommitOneLine};

use crate::WorkingDirectory;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForcePushOperation {
    Amend(Box<Commit>),
}

impl ForcePushOperation {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Amend(_) => "Amend",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommitPopup {
    WarnLocalChangesBeforeUndo {
        commit: Box<Commit>,
        working_directory: WorkingDirectory,
    },
    WarningBeforeReset {
        commit: Box<Commit>,
    },
    ConfirmCheckoutCommit {
        commit: CommitOneLine,
    },
    WarnForcePush(ForcePushOperation),
}
