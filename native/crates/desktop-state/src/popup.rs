use std::path::PathBuf;

use desktop_models::Repository;

use crate::ErrorNotice;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Popup {
    AddExistingRepository { path: Option<PathBuf> },
    CreateRepository { path: Option<PathBuf> },
    CloneRepository { url: Option<String> },
    RemoveRepository { repository: Box<Repository> },
    Error(ErrorNotice),
    ConfirmCommitFilteredChanges,
}
