use std::collections::HashMap;

use crate::{AppFileStatus, AppFileStatusKind, DiffSelection, DiffSelectionType};

fn change_id(path: &str, status: &AppFileStatus) -> String {
    let kind = status.kind().label();
    status.old_path().map_or_else(
        || format!("{kind}+{path}"),
        |old_path| format!("{kind}+{path}+{old_path}"),
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorkingDirectoryFileChange {
    pub path: String,
    pub status: AppFileStatus,
    pub selection: DiffSelection,
}

impl WorkingDirectoryFileChange {
    pub const fn new(path: String, status: AppFileStatus, selection: DiffSelection) -> Self {
        Self {
            path,
            status,
            selection,
        }
    }

    pub fn id(&self) -> String {
        change_id(&self.path, &self.status)
    }

    pub const fn kind(&self) -> AppFileStatusKind {
        self.status.kind()
    }

    #[must_use]
    pub fn with_include_all(&self, is_included: bool) -> Self {
        let selection = if is_included {
            self.selection.with_select_all()
        } else {
            self.selection.with_select_none()
        };
        self.with_selection(selection)
    }

    #[must_use]
    pub fn with_selection(&self, selection: DiffSelection) -> Self {
        Self::new(self.path.clone(), self.status.clone(), selection)
    }

    pub fn is_included_in_commit(&self) -> bool {
        self.selection.selection_type() == DiffSelectionType::All
    }

    pub fn is_excluded_from_commit(&self) -> bool {
        self.selection.selection_type() == DiffSelectionType::None
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommittedFileChange {
    pub path: String,
    pub status: AppFileStatus,
    pub commitish: String,
    pub parent_commitish: String,
}

impl CommittedFileChange {
    pub fn id(&self) -> String {
        change_id(&self.path, &self.status)
    }

    pub const fn kind(&self) -> AppFileStatusKind {
        self.status.kind()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IncludeAllState {
    All,
    Partial,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkingDirectoryStatus {
    files: Vec<WorkingDirectoryFileChange>,
    include_all: IncludeAllState,
    index_by_id: HashMap<String, usize>,
}

impl WorkingDirectoryStatus {
    pub fn from_files(files: Vec<WorkingDirectoryFileChange>) -> Self {
        let include_all = include_all_state(&files);
        Self::new(files, include_all)
    }

    fn new(files: Vec<WorkingDirectoryFileChange>, include_all: IncludeAllState) -> Self {
        let index_by_id = files
            .iter()
            .enumerate()
            .map(|(index, file)| (file.id(), index))
            .collect();
        Self {
            files,
            include_all,
            index_by_id,
        }
    }

    pub fn files(&self) -> &[WorkingDirectoryFileChange] {
        &self.files
    }

    pub const fn include_all(&self) -> IncludeAllState {
        self.include_all
    }

    #[must_use]
    pub fn with_include_all_files(&self, is_included: bool) -> Self {
        let files = self
            .files
            .iter()
            .map(|file| file.with_include_all(is_included))
            .collect();
        let include_all = if is_included {
            IncludeAllState::All
        } else {
            IncludeAllState::None
        };
        Self::new(files, include_all)
    }

    pub fn find_file_index_by_id(&self, id: &str) -> Option<usize> {
        self.index_by_id.get(id).copied()
    }

    pub fn find_file_with_id(&self, id: &str) -> Option<&WorkingDirectoryFileChange> {
        self.files.get(self.find_file_index_by_id(id)?)
    }
}

fn include_all_state(files: &[WorkingDirectoryFileChange]) -> IncludeAllState {
    if files
        .iter()
        .all(WorkingDirectoryFileChange::is_included_in_commit)
    {
        IncludeAllState::All
    } else if files
        .iter()
        .all(WorkingDirectoryFileChange::is_excluded_from_commit)
    {
        IncludeAllState::None
    } else {
        IncludeAllState::Partial
    }
}

#[cfg(test)]
mod tests {
    use super::{IncludeAllState, WorkingDirectoryFileChange, WorkingDirectoryStatus};
    use crate::{AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection};

    fn change(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
        WorkingDirectoryFileChange::new(
            path.to_owned(),
            AppFileStatus::new(detail),
            DiffSelection::from_initial_selection(InitialSelection::All),
        )
    }

    #[test]
    fn identifies_files_by_kind_and_paths() {
        let renamed = change(
            "new.md",
            AppFileStatusDetail::Renamed {
                old_path: "old.md".to_owned(),
                includes_modifications: false,
            },
        );
        assert_eq!(renamed.id(), "Renamed+new.md+old.md");
        assert_eq!(
            change("a.md", AppFileStatusDetail::Modified).id(),
            "Modified+a.md"
        );
    }

    #[test]
    fn tracks_whether_every_file_is_included() {
        let status = WorkingDirectoryStatus::from_files(vec![
            change("a.md", AppFileStatusDetail::Modified),
            change("b.md", AppFileStatusDetail::New),
        ]);
        assert_eq!(status.include_all(), IncludeAllState::All);
        assert_eq!(status.find_file_index_by_id("New+b.md"), Some(1));
        assert_eq!(status.find_file_with_id("Deleted+b.md"), None);

        let none = status.with_include_all_files(false);
        assert_eq!(none.include_all(), IncludeAllState::None);

        let mut files = none.files().to_vec();
        files[0] = files[0].with_include_all(true);
        let partial = WorkingDirectoryStatus::from_files(files);
        assert_eq!(partial.include_all(), IncludeAllState::Partial);
        assert_eq!(
            WorkingDirectoryStatus::from_files(Vec::new()).include_all(),
            IncludeAllState::All
        );
    }
}
