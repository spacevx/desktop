use desktop_models::WorkingDirectoryFileChange;

use super::has_unresolved_conflicts;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitConflicts {
    pub has_excluded_conflicted_files: bool,
    pub selected_conflicted_files: Vec<WorkingDirectoryFileChange>,
}

pub fn commit_conflicts(files: &[WorkingDirectoryFileChange]) -> CommitConflicts {
    let has_excluded_conflicted_files = files
        .iter()
        .any(|file| file.status.conflict().is_some() && file.is_excluded_from_commit());
    let selected_conflicted_files = files
        .iter()
        .filter(|file| !file.is_excluded_from_commit())
        .filter(|file| {
            file.status
                .conflict()
                .is_some_and(|status| has_unresolved_conflicts(status, None))
        })
        .cloned()
        .collect();
    CommitConflicts {
        has_excluded_conflicted_files,
        selected_conflicted_files,
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{
        AppFileStatus, AppFileStatusDetail, ConflictedFileStatus, DiffSelection, InitialSelection,
        UnmergedEntry, UnmergedEntrySummary, WorkingDirectoryFileChange,
    };

    use super::commit_conflicts;

    fn conflicted(
        path: &str,
        markers: usize,
        selection: InitialSelection,
    ) -> WorkingDirectoryFileChange {
        let status = ConflictedFileStatus::WithMarkers {
            entry: UnmergedEntry::new(UnmergedEntrySummary::BothModified, None),
            conflict_marker_count: markers,
        };
        WorkingDirectoryFileChange::new(
            path.to_owned(),
            AppFileStatus::new(AppFileStatusDetail::Conflicted(status)),
            DiffSelection::from_initial_selection(selection),
        )
    }

    #[test]
    fn warns_about_selected_files_that_still_have_markers() {
        let files = vec![
            conflicted("markers", 3, InitialSelection::All),
            conflicted("resolved", 0, InitialSelection::All),
            conflicted("excluded", 3, InitialSelection::None),
        ];
        let found = commit_conflicts(&files);
        assert!(found.has_excluded_conflicted_files);
        let paths: Vec<&str> = found
            .selected_conflicted_files
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(paths, ["markers"]);
    }

    #[test]
    fn finds_nothing_once_every_conflict_is_resolved() {
        let found = commit_conflicts(&[conflicted("resolved", 0, InitialSelection::All)]);
        assert!(!found.has_excluded_conflicted_files);
        assert_eq!(found.selected_conflicted_files, Vec::new());
    }
}
