use std::collections::HashMap;

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, FileEntry, GitStatusEntry, InitialSelection,
    OrdinaryChange, WorkingDirectoryFileChange,
};

use super::conflicts::ConflictDetails;
use crate::{
    GitError,
    status_parser::{StatusEntry, map_status},
};

const OPERATION_NAME: &str = "getStatus";
const UNCHANGED_RENAME_SCORE: u8 = 100;

fn convert_to_app_status(
    path: &str,
    entry: FileEntry,
    conflict_details: &ConflictDetails,
    old_path: Option<&str>,
) -> Result<AppFileStatus, GitError> {
    match (entry, old_path) {
        (FileEntry::Ordinary { change, state }, _) => {
            let detail = match change {
                OrdinaryChange::Added => AppFileStatusDetail::New,
                OrdinaryChange::Modified => AppFileStatusDetail::Modified,
                OrdinaryChange::Deleted => AppFileStatusDetail::Deleted,
            };
            Ok(AppFileStatus::new(detail).with_submodule_status(state.submodule_status))
        }
        (FileEntry::Copied { state, .. }, Some(old_path)) => {
            let detail = AppFileStatusDetail::Copied {
                old_path: old_path.to_owned(),
                includes_modifications: false,
            };
            Ok(AppFileStatus::new(detail).with_submodule_status(state.submodule_status))
        }
        (FileEntry::Renamed { state, score }, Some(old_path)) => {
            let detail = AppFileStatusDetail::Renamed {
                old_path: old_path.to_owned(),
                includes_modifications: state.working_tree == Some(GitStatusEntry::Modified)
                    || score.is_some_and(|score| score < UNCHANGED_RENAME_SCORE),
            };
            Ok(AppFileStatus::new(detail).with_submodule_status(state.submodule_status))
        }
        (FileEntry::Untracked { submodule_status }, _) => {
            Ok(AppFileStatus::new(AppFileStatusDetail::Untracked)
                .with_submodule_status(submodule_status))
        }
        (FileEntry::Conflicted(unmerged), _) => Ok(AppFileStatus::new(
            AppFileStatusDetail::Conflicted(conflict_details.conflicted_state(unmerged, path)),
        )),
        (FileEntry::Copied { .. } | FileEntry::Renamed { .. }, None) => Err(GitError::unexpected(
            OPERATION_NAME,
            format!("Unknown file status for {path}"),
        )),
    }
}

fn is_added_then_deleted(status: FileEntry) -> bool {
    match status {
        FileEntry::Ordinary { state, .. } => {
            state.index == Some(GitStatusEntry::Added)
                && state.working_tree == Some(GitStatusEntry::Deleted)
        }
        FileEntry::Renamed { .. }
        | FileEntry::Copied { .. }
        | FileEntry::Conflicted(_)
        | FileEntry::Untracked { .. } => false,
    }
}

fn initial_selection(status: &AppFileStatus) -> InitialSelection {
    let is_submodule_without_commit_change = status
        .submodule_status
        .is_some_and(|submodule| !submodule.has_commit_changed);
    if status.detail == AppFileStatusDetail::Modified && is_submodule_without_commit_change {
        InitialSelection::None
    } else {
        InitialSelection::All
    }
}

#[derive(Debug, Default)]
pub(crate) struct StatusFiles {
    slots: Vec<Option<WorkingDirectoryFileChange>>,
    slot_by_path: HashMap<String, usize>,
}

impl StatusFiles {
    fn remove(&mut self, path: &str) {
        if let Some(index) = self.slot_by_path.remove(path)
            && let Some(slot) = self.slots.get_mut(index)
        {
            *slot = None;
        }
    }

    fn set(&mut self, file: WorkingDirectoryFileChange) {
        let existing = self
            .slot_by_path
            .get(&file.path)
            .and_then(|index| self.slots.get_mut(*index));
        if let Some(slot) = existing {
            *slot = Some(file);
        } else {
            self.slot_by_path
                .insert(file.path.clone(), self.slots.len());
            self.slots.push(Some(file));
        }
    }

    pub(crate) fn add(
        &mut self,
        entry: &StatusEntry,
        conflict_details: &ConflictDetails,
    ) -> Result<(), GitError> {
        let status = map_status(
            &entry.status_code,
            &entry.submodule_status_code,
            entry.rename_or_copy_score,
        );
        if is_added_then_deleted(status) {
            return Ok(());
        }
        if matches!(status, FileEntry::Untracked { .. }) {
            self.remove(&entry.path);
        }
        let app_status = convert_to_app_status(
            &entry.path,
            status,
            conflict_details,
            entry.old_path.as_deref(),
        )?;
        let selection = DiffSelection::from_initial_selection(initial_selection(&app_status));
        self.set(WorkingDirectoryFileChange::new(
            entry.path.clone(),
            app_status,
            selection,
        ));
        Ok(())
    }

    pub(crate) fn into_files(self) -> Vec<WorkingDirectoryFileChange> {
        self.slots.into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{AppFileStatusKind, DiffSelectionType};

    use super::StatusFiles;
    use crate::status::conflicts::ConflictDetails;
    use crate::status_parser::StatusEntry;

    fn entry(status_code: &str, submodule_status_code: &str, path: &str) -> StatusEntry {
        StatusEntry {
            path: path.to_owned(),
            status_code: status_code.to_owned(),
            submodule_status_code: submodule_status_code.to_owned(),
            old_path: None,
            rename_or_copy_score: None,
        }
    }

    fn collect(entries: &[StatusEntry]) -> StatusFiles {
        let mut files = StatusFiles::default();
        for entry in entries {
            files.add(entry, &ConflictDetails::default()).unwrap();
        }
        files
    }

    #[test]
    fn skips_files_added_to_the_index_then_deleted() {
        let files = collect(&[entry("AD", "N...", "gone"), entry(".M", "N...", "kept")]);
        let files = files.into_files();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "kept");
    }

    #[test]
    fn keeps_one_entry_when_an_untracked_file_replaces_a_staged_delete() {
        let files = collect(&[
            entry("D.", "N...", "replaced"),
            entry(".M", "N...", "other"),
            entry("??", "????", "replaced"),
        ]);
        let files = files.into_files();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "other");
        assert_eq!(files[1].path, "replaced");
        assert_eq!(files[1].kind(), AppFileStatusKind::Untracked);
    }

    #[test]
    fn keeps_the_position_of_a_path_reported_twice() {
        let files = collect(&[
            entry("D.", "N...", "twice"),
            entry(".M", "N...", "other"),
            entry(".M", "N...", "twice"),
        ]);
        let files = files.into_files();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "twice");
        assert_eq!(files[0].kind(), AppFileStatusKind::Modified);
    }

    #[test]
    fn deselects_submodules_whose_commit_did_not_change() {
        let files = collect(&[
            entry(".M", "S.M.", "dirty-submodule"),
            entry(".M", "SC..", "moved-submodule"),
            entry(".M", "N...", "file"),
        ]);
        let selections: Vec<DiffSelectionType> = files
            .into_files()
            .iter()
            .map(|file| file.selection.selection_type())
            .collect();
        assert_eq!(
            selections,
            [
                DiffSelectionType::None,
                DiffSelectionType::All,
                DiffSelectionType::All
            ]
        );
    }

    #[test]
    fn rejects_a_rename_without_its_original_path() {
        let mut files = StatusFiles::default();
        let renamed = entry("R.", "N...", "new");
        assert!(files.add(&renamed, &ConflictDetails::default()).is_err());
    }
}
