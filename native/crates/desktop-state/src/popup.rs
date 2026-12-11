use std::path::PathBuf;

use desktop_git::StashEntry;
use desktop_models::{Branch, Repository, WorkingDirectoryFileChange};

use gpui_kit::Entity;

use crate::{
    BranchPopup, CommitPopup, CredentialPopup, DiscardRequest, DiscardSelectionRequest,
    ErrorNotice, HookFailedRequest, IntegrationPopup, OperationPopup, PreferencesTab,
    TerminalOutput, UnknownCoAuthorsRequest, WorktreePopup,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Popup {
    AddExistingRepository {
        path: Option<PathBuf>,
    },
    CreateRepository {
        path: Option<PathBuf>,
    },
    CloneRepository {
        url: Option<String>,
    },
    RemoveRepository {
        repository: Box<Repository>,
    },
    Error(ErrorNotice),
    ConfirmCommitFilteredChanges,
    ConfirmDiscardChanges(Box<DiscardRequest>),
    ConfirmDiscardSelection(Box<DiscardSelectionRequest>),
    DiscardChangesRetry {
        files: Vec<WorkingDirectoryFileChange>,
    },
    ConfirmDiscardStash {
        stash: Box<StashEntry>,
    },
    ConfirmOverwriteStash {
        branch: Option<Box<Branch>>,
    },
    StashAndSwitchBranch {
        branch: Box<Branch>,
    },
    Branches(Box<BranchPopup>),
    Commit(Box<CommitPopup>),
    CommitProgress(Entity<TerminalOutput>),
    HookFailed(Box<HookFailedRequest>),
    Worktree(Box<WorktreePopup>),
    Operation(Box<OperationPopup>),
    UnknownCoAuthors(Box<UnknownCoAuthorsRequest>),
    Integration(Box<IntegrationPopup>),
    Credentials(Box<CredentialPopup>),
    SignIn,
    Preferences(PreferencesTab),
}
