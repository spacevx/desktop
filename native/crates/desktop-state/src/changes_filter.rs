use std::{
    collections::{BTreeSet, HashSet},
    ops::Range,
};

use desktop_models::{
    AppFileStatusKind, DiffSelectionType, IncludeAllState, WorkingDirectoryFileChange,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileFilterOption {
    IncludedInCommit,
    ExcludedFromCommit,
    NewFiles,
    ModifiedFiles,
    DeletedFiles,
}

impl FileFilterOption {
    pub const ALL: [Self; 5] = [
        Self::IncludedInCommit,
        Self::ExcludedFromCommit,
        Self::NewFiles,
        Self::ModifiedFiles,
        Self::DeletedFiles,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::IncludedInCommit => "Included in commit",
            Self::ExcludedFromCommit => "Excluded from commit",
            Self::NewFiles => "New files",
            Self::ModifiedFiles => "Modified files",
            Self::DeletedFiles => "Deleted files",
        }
    }

    pub fn matches(self, file: &WorkingDirectoryFileChange) -> bool {
        match self {
            Self::IncludedInCommit => file.is_included_in_commit(),
            Self::ExcludedFromCommit => file.is_excluded_from_commit(),
            Self::NewFiles => matches!(
                file.kind(),
                AppFileStatusKind::New | AppFileStatusKind::Untracked
            ),
            Self::ModifiedFiles => file.kind() == AppFileStatusKind::Modified,
            Self::DeletedFiles => file.kind() == AppFileStatusKind::Deleted,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChangesFilterVisibility {
    #[default]
    Shown,
    Hidden,
}

impl ChangesFilterVisibility {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileListFilter {
    text: String,
    options: BTreeSet<FileFilterOption>,
}

impl FileListFilter {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str) -> bool {
        if self.text == text {
            return false;
        }
        text.clone_into(&mut self.text);
        true
    }

    pub fn is_enabled(&self, option: FileFilterOption) -> bool {
        self.options.contains(&option)
    }

    pub fn toggle(&mut self, option: FileFilterOption) {
        if !self.options.remove(&option) {
            self.options.insert(option);
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.options.clear();
    }

    pub fn show_only_included_files(&mut self) {
        self.clear();
        self.options.insert(FileFilterOption::IncludedInCommit);
    }

    pub fn active_option_count(&self) -> usize {
        self.options.len()
    }

    pub fn has_active_filters(&self) -> bool {
        !self.text.is_empty() || !self.options.is_empty()
    }

    pub fn matches_options(&self, file: &WorkingDirectoryFileChange) -> bool {
        self.options.iter().all(|option| option.matches(file))
    }

    pub fn no_results_message(&self) -> Option<String> {
        let quoted = (!self.text.is_empty()).then(|| format!("\"{}\"", self.text));
        let active: Vec<String> = quoted
            .into_iter()
            .chain(self.options.iter().map(|option| option.label().to_owned()))
            .collect();
        let list = match active.as_slice() {
            [] => return None,
            [only] => only.clone(),
            [first, second] => format!("{first} and {second}"),
            [leading @ .., last] => format!("{}, and {last}", leading.join(", ")),
        };
        Some(format!(
            "Sorry, I can't find any changed files matching the following filters: {list}"
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathMatch {
    pub score: u32,
    pub ranges: Vec<Range<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilteredFile {
    pub index: usize,
    pub matches: Vec<Range<usize>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilteredFiles {
    rows: Vec<FilteredFile>,
    total: usize,
}

impl FilteredFiles {
    pub fn all(total: usize) -> Self {
        let rows = (0..total)
            .map(|index| FilteredFile {
                index,
                matches: Vec::new(),
            })
            .collect();
        Self { rows, total }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub const fn total(&self) -> usize {
        self.total
    }

    pub fn is_complete(&self) -> bool {
        self.rows.len() == self.total
    }

    pub fn file_index(&self, row: usize) -> Option<usize> {
        self.rows.get(row).map(|filtered| filtered.index)
    }

    pub fn row_of(&self, file_index: usize) -> Option<usize> {
        self.rows
            .iter()
            .position(|filtered| filtered.index == file_index)
    }

    pub fn matches(&self, row: usize) -> &[Range<usize>] {
        self.rows
            .get(row)
            .map_or(&[], |filtered| filtered.matches.as_slice())
    }

    pub fn file_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().map(|filtered| filtered.index)
    }

    pub fn files<'a>(
        &'a self,
        files: &'a [WorkingDirectoryFileChange],
    ) -> impl Iterator<Item = &'a WorkingDirectoryFileChange> + 'a {
        self.file_indices().filter_map(|index| files.get(index))
    }
}

pub fn filter_files(
    files: &[WorkingDirectoryFileChange],
    filter: &FileListFilter,
    visibility: ChangesFilterVisibility,
    matcher: impl Fn(&str, &str) -> Option<PathMatch>,
) -> FilteredFiles {
    let total = files.len();
    if visibility == ChangesFilterVisibility::Hidden {
        return FilteredFiles::all(total);
    }
    let candidates = files
        .iter()
        .enumerate()
        .filter(|(_, file)| filter.matches_options(file));
    let query = filter.text();
    let rows = if query.is_empty() {
        candidates
            .map(|(index, _)| FilteredFile {
                index,
                matches: Vec::new(),
            })
            .collect()
    } else {
        let mut scored: Vec<(u32, FilteredFile)> = candidates
            .filter_map(|(index, file)| {
                let found = matcher(query, &file.path)?;
                Some((
                    found.score,
                    FilteredFile {
                        index,
                        matches: found.ranges,
                    },
                ))
            })
            .collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        scored.into_iter().map(|(_, filtered)| filtered).collect()
    };
    FilteredFiles { rows, total }
}

pub fn option_count(
    files: &[WorkingDirectoryFileChange],
    filtered: &FilteredFiles,
    option: FileFilterOption,
) -> usize {
    filtered
        .files(files)
        .filter(|file| option.matches(file))
        .count()
}

pub fn filtered_include_state(
    files: &[WorkingDirectoryFileChange],
    filtered: &FilteredFiles,
) -> IncludeAllState {
    let mut shared: Option<IncludeAllState> = None;
    for file in filtered.files(files) {
        let state = match file.selection.selection_type() {
            DiffSelectionType::All => IncludeAllState::All,
            DiffSelectionType::None => IncludeAllState::None,
            DiffSelectionType::Partial => return IncludeAllState::Partial,
        };
        match shared {
            Some(previous) if previous != state => return IncludeAllState::Partial,
            Some(_) | None => shared = Some(state),
        }
    }
    shared.unwrap_or(IncludeAllState::None)
}

pub fn is_committing_hidden_file(
    files: &[WorkingDirectoryFileChange],
    filtered: &FilteredFiles,
    filter: &FileListFilter,
) -> bool {
    if !filter.has_active_filters() || filtered.is_complete() {
        return false;
    }
    let visible: HashSet<usize> = filtered.file_indices().collect();
    files
        .iter()
        .enumerate()
        .filter(|(_, file)| !file.is_excluded_from_commit())
        .any(|(index, _)| !visible.contains(&index))
}

pub fn committed_file_count(files: &[WorkingDirectoryFileChange]) -> usize {
    files
        .iter()
        .filter(|file| !file.is_excluded_from_commit())
        .count()
}

#[cfg(test)]
mod tests;
