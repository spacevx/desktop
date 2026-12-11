mod app_state;
mod changes;
mod changes_labels;
mod commit_form;
mod error;
mod file_selection;
mod foldout;
mod operations;
mod path_text;
mod popup;
mod repositories;
mod repository_state;
mod services;
mod snapshot;
#[cfg(test)]
mod test_support;
mod tip;

pub use app_state::{AppState, CloningRepository, DEFAULT_SIDEBAR_WIDTH};
pub use changes::{ChangesState, PartialSelections};
pub use changes_labels::{changed_files_counter, changed_files_label};
pub use commit_form::{CommitBlocker, CommitButtonLabel, CommitForm, commit_branch_name};
pub use error::{ErrorNotice, StateError};
pub use file_selection::{
    SelectionDirection, SelectionGesture, selection_after_click, selection_after_extension,
};
pub use foldout::Foldout;
pub use operations::{
    NetworkOperation, NetworkRequest, ProgressSender, clone_repository, commit_changes,
    load_working_directory_diff, run_network_operation, switch_branch,
};
pub use path_text::{
    PathText, fit_path_text, normalize_path, path_text, truncate_mid, truncate_path,
};
pub use popup::Popup;
pub use repositories::{
    AddedRepositories, add_repositories, last_selected_repository_id, load_repositories,
    match_existing_repository, remember_selected_repository, remove_repository,
};
pub use repository_state::{
    CommitMessage, NetworkActivity, RepositoryEvent, RepositorySection, RepositoryState,
};
pub use services::{Services, Storage};
pub use snapshot::{RepositorySnapshot, find_default_branch, find_default_remote, load_snapshot};
pub use tip::Tip;
