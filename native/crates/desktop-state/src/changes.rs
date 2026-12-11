use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use desktop_models::{
    Diff, DiffSelection, DiffSelectionType, WorkingDirectoryFileChange, WorkingDirectoryStatus,
};

use crate::DiffSyntax;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartialSelections {
    Keep,
    Clear,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesState {
    working_directory: WorkingDirectoryStatus,
    selected_file_ids: Vec<String>,
    diff: Option<Arc<Diff>>,
    syntax: Option<Arc<DiffSyntax>>,
}

impl Default for ChangesState {
    fn default() -> Self {
        Self {
            working_directory: WorkingDirectoryStatus::from_files(Vec::new()),
            selected_file_ids: Vec::new(),
            diff: None,
            syntax: None,
        }
    }
}

fn merged_file(
    file: &WorkingDirectoryFileChange,
    existing: Option<&&WorkingDirectoryFileChange>,
    partial_selections: PartialSelections,
) -> WorkingDirectoryFileChange {
    let Some(existing) = existing else {
        return file.clone();
    };
    let is_partial = existing.selection.selection_type() == DiffSelectionType::Partial;
    match partial_selections {
        PartialSelections::Clear if is_partial => file.with_include_all(false),
        PartialSelections::Clear | PartialSelections::Keep => {
            file.with_selection(existing.selection.clone())
        }
    }
}

fn selectable_lines(diff: &Diff) -> BTreeSet<usize> {
    let Some(text) = diff.as_text() else {
        return BTreeSet::new();
    };
    text.hunks
        .iter()
        .flat_map(|hunk| {
            hunk.lines
                .iter()
                .enumerate()
                .filter(|(_, line)| line.is_includeable_line())
                .map(|(index, _)| hunk.unified_diff_start + index)
        })
        .collect()
}

impl ChangesState {
    pub const fn working_directory(&self) -> &WorkingDirectoryStatus {
        &self.working_directory
    }

    pub fn selected_file_ids(&self) -> &[String] {
        &self.selected_file_ids
    }

    pub const fn diff(&self) -> Option<&Arc<Diff>> {
        self.diff.as_ref()
    }

    pub const fn syntax(&self) -> Option<&Arc<DiffSyntax>> {
        self.syntax.as_ref()
    }

    pub fn selected_file(&self) -> Option<&WorkingDirectoryFileChange> {
        match self.selected_file_ids.as_slice() {
            [id] => self.working_directory.find_file_with_id(id),
            _ => None,
        }
    }

    pub fn is_selected(&self, id: &str) -> bool {
        self.selected_file_ids.iter().any(|selected| selected == id)
    }

    pub fn included_files(&self) -> Vec<WorkingDirectoryFileChange> {
        self.working_directory
            .files()
            .iter()
            .filter(|file| !file.is_excluded_from_commit())
            .cloned()
            .collect()
    }

    pub fn update_from_status(
        &mut self,
        status: &WorkingDirectoryStatus,
        partial_selections: PartialSelections,
    ) {
        let files_by_id: HashMap<String, &WorkingDirectoryFileChange> = self
            .working_directory
            .files()
            .iter()
            .map(|file| (file.id(), file))
            .collect();
        let mut merged: Vec<WorkingDirectoryFileChange> = status
            .files()
            .iter()
            .map(|file| merged_file(file, files_by_id.get(&file.id()), partial_selections))
            .collect();
        merged.sort_by_cached_key(|file| file.path.to_lowercase());

        let merged_ids: HashSet<String> =
            merged.iter().map(WorkingDirectoryFileChange::id).collect();
        let mut selected: Vec<String> = self
            .selected_file_ids
            .iter()
            .filter(|id| merged_ids.contains(*id))
            .cloned()
            .collect();
        if selected.is_empty()
            && let Some(first) = merged.first()
        {
            selected.push(first.id());
        }

        let is_same_single_selection = selected.len() == 1 && self.selected_file_ids == selected;
        if !is_same_single_selection {
            self.diff = None;
            self.syntax = None;
        }
        self.selected_file_ids = selected;
        self.working_directory = WorkingDirectoryStatus::from_files(merged);
    }

    pub fn select_files(&mut self, ids: Vec<String>) {
        self.selected_file_ids = ids;
        self.diff = None;
        self.syntax = None;
    }

    fn replace_file(
        &mut self,
        id: &str,
        update: impl FnOnce(&WorkingDirectoryFileChange) -> WorkingDirectoryFileChange,
    ) -> bool {
        let Some(index) = self.working_directory.find_file_index_by_id(id) else {
            return false;
        };
        let mut files = self.working_directory.files().to_vec();
        let Some(file) = files.get_mut(index) else {
            return false;
        };
        *file = update(file);
        self.working_directory = WorkingDirectoryStatus::from_files(files);
        true
    }

    pub fn set_file_included(&mut self, id: &str, is_included: bool) -> bool {
        self.replace_file(id, |file| file.with_include_all(is_included))
    }

    pub fn set_file_selection(&mut self, id: &str, selection: DiffSelection) -> bool {
        self.replace_file(id, |file| file.with_selection(selection))
    }

    pub fn set_all_included(&mut self, is_included: bool) {
        self.working_directory = self.working_directory.with_include_all_files(is_included);
    }

    pub fn apply_diff(&mut self, file_id: &str, diff: Diff) -> bool {
        let is_still_selected = self
            .selected_file()
            .is_some_and(|file| file.id() == file_id);
        if !is_still_selected {
            return false;
        }
        let lines = selectable_lines(&diff);
        self.replace_file(file_id, |file| {
            file.with_selection(file.selection.with_selectable_lines(lines))
        });
        if self.diff.as_deref() != Some(&diff) {
            self.syntax = None;
        }
        self.diff = Some(Arc::new(diff));
        true
    }

    pub fn apply_syntax(&mut self, file_id: &str, diff: &Arc<Diff>, syntax: DiffSyntax) -> bool {
        let is_current = self
            .selected_file()
            .is_some_and(|file| file.id() == file_id)
            && self
                .diff
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, diff));
        if is_current {
            self.syntax = Some(Arc::new(syntax));
        }
        is_current
    }
}

#[cfg(test)]
mod tests;
