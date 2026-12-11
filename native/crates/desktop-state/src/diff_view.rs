use std::sync::Arc;

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, ConflictedFileStatus, Diff, ImageDiff, LineEndingsChange,
    SubmoduleDiff, TextDiff, WorkingDirectoryFileChange,
};

use crate::{
    ChangesState, DiffRow, HunkExpansion, ImageDiffLayout, RepositoryState, SplitRow,
    SubmoduleAccess, SubmoduleDiffModel, build_diff_rows, line_number_digit_count, split_diff_rows,
};

const DISPLAY_SEPARATOR: char = '\\';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangesContent {
    Nothing,
    NoChanges,
    MultipleSelection { count: usize },
    SingleFile,
}

impl ChangesContent {
    pub fn of(changes: &ChangesState) -> Self {
        let count = changes.selected_file_ids().len();
        if count > 1 {
            Self::MultipleSelection { count }
        } else if changes.working_directory().files().is_empty() {
            Self::NoChanges
        } else if changes.selected_file().is_some() {
            Self::SingleFile
        } else {
            Self::Nothing
        }
    }

    pub fn of_repository(repository: &RepositoryState) -> Self {
        if repository.has_loaded() && !repository.is_missing() {
            Self::of(repository.changes())
        } else {
            Self::Nothing
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LargeDiffs {
    #[default]
    Collapsed,
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyDiffMessage {
    EmptyFile,
    RenamedWithChanges,
    RenamedWithoutChanges,
    ManualConflict,
    NoContentChanges,
}

impl EmptyDiffMessage {
    pub const fn text(self) -> &'static str {
        match self {
            Self::EmptyFile => "The file is empty",
            Self::RenamedWithChanges => "The file was renamed and includes changes.",
            Self::RenamedWithoutChanges => "The file was renamed but not changed",
            Self::ManualConflict => {
                "The file is in conflict and must be resolved via the command line."
            }
            Self::NoContentChanges => "No content changes found",
        }
    }

    const fn of(status: &AppFileStatus) -> Self {
        match &status.detail {
            AppFileStatusDetail::New | AppFileStatusDetail::Untracked => Self::EmptyFile,
            AppFileStatusDetail::Renamed {
                includes_modifications: true,
                ..
            } => Self::RenamedWithChanges,
            AppFileStatusDetail::Renamed {
                includes_modifications: false,
                ..
            } => Self::RenamedWithoutChanges,
            AppFileStatusDetail::Conflicted(ConflictedFileStatus::Manual { .. }) => {
                Self::ManualConflict
            }
            AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers { .. })
            | AppFileStatusDetail::Modified
            | AppFileStatusDetail::Deleted
            | AppFileStatusDetail::Copied { .. } => Self::NoContentChanges,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffPresentation<'a> {
    Text(&'a TextDiff),
    Empty(EmptyDiffMessage),
    Binary,
    TooLarge,
    Unrenderable,
    Image(&'a ImageDiff),
    Submodule(&'a SubmoduleDiff),
}

impl<'a> DiffPresentation<'a> {
    pub fn of(file: &WorkingDirectoryFileChange, diff: &'a Diff, large_diffs: LargeDiffs) -> Self {
        Self::of_status(&file.status, diff, large_diffs)
    }

    pub fn of_status(status: &AppFileStatus, diff: &'a Diff, large_diffs: LargeDiffs) -> Self {
        match diff {
            Diff::Text(text) if text.hunks.is_empty() => Self::Empty(EmptyDiffMessage::of(status)),
            Diff::Text(text) => Self::Text(text),
            Diff::LargeText(text) => match large_diffs {
                LargeDiffs::Shown => Self::Text(text),
                LargeDiffs::Collapsed => Self::TooLarge,
            },
            Diff::Binary => Self::Binary,
            Diff::Unrenderable => Self::Unrenderable,
            Diff::Image(images) => Self::Image(images),
            Diff::Submodule(submodule) => Self::Submodule(submodule),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextDiffRows {
    pub rows: Vec<DiffRow>,
    pub split_rows: Vec<SplitRow>,
    pub line_number_digits: u8,
    pub line_endings_change: Option<LineEndingsChange>,
    pub has_hidden_bidi_characters: bool,
}

impl TextDiffRows {
    pub fn build(text: &TextDiff, expansion: HunkExpansion) -> Self {
        let rows = build_diff_rows(text, expansion);
        Self {
            split_rows: split_diff_rows(&rows),
            rows,
            line_number_digits: line_number_digit_count(text.max_line_number),
            line_endings_change: text.line_endings_change,
            has_hidden_bidi_characters: text.has_hidden_bidi_characters,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffBody {
    Text(TextDiffRows),
    Empty(EmptyDiffMessage),
    Binary,
    TooLarge,
    Unrenderable,
    Image(Arc<ImageDiffLayout>),
    Submodule(Arc<SubmoduleDiffModel>),
}

impl DiffBody {
    pub fn prepare(
        file: &WorkingDirectoryFileChange,
        diff: &Diff,
        large_diffs: LargeDiffs,
    ) -> Self {
        Self::prepare_for_status(&file.status, diff, large_diffs)
    }

    pub fn prepare_for_status(
        status: &AppFileStatus,
        diff: &Diff,
        large_diffs: LargeDiffs,
    ) -> Self {
        match DiffPresentation::of_status(status, diff, large_diffs) {
            DiffPresentation::Text(text) => {
                Self::Text(TextDiffRows::build(text, HunkExpansion::Disabled))
            }
            DiffPresentation::Empty(message) => Self::Empty(message),
            DiffPresentation::Binary => Self::Binary,
            DiffPresentation::TooLarge => Self::TooLarge,
            DiffPresentation::Unrenderable => Self::Unrenderable,
            DiffPresentation::Image(images) => {
                Self::Image(Arc::new(ImageDiffLayout::prepare(images, status.kind())))
            }
            DiffPresentation::Submodule(submodule) => Self::Submodule(Arc::new(
                SubmoduleDiffModel::of(submodule, SubmoduleAccess::Committable),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayPath {
    pub directory: Option<String>,
    pub file_name: String,
}

impl DisplayPath {
    pub fn new(path: &str) -> Self {
        let normalized: String = path
            .split(['/', '\\'])
            .filter(|segment| !segment.is_empty())
            .collect::<Vec<_>>()
            .join(&DISPLAY_SEPARATOR.to_string());
        match normalized.rsplit_once(DISPLAY_SEPARATOR) {
            Some((directory, file_name)) => Self {
                directory: Some(directory.to_owned()),
                file_name: file_name.to_owned(),
            },
            None => Self {
                directory: None,
                file_name: normalized,
            },
        }
    }

    pub fn full(&self) -> String {
        match &self.directory {
            Some(directory) => format!("{directory}{DISPLAY_SEPARATOR}{}", self.file_name),
            None => self.file_name.clone(),
        }
    }
}

pub const fn status_label(status: &AppFileStatus) -> &'static str {
    match &status.detail {
        AppFileStatusDetail::New | AppFileStatusDetail::Untracked => "New",
        AppFileStatusDetail::Modified => "Modified",
        AppFileStatusDetail::Deleted => "Deleted",
        AppFileStatusDetail::Renamed { .. } => "Renamed",
        AppFileStatusDetail::Copied { .. } => "Copied",
        AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers {
            conflict_marker_count: 0,
            ..
        }) => "Resolved",
        AppFileStatusDetail::Conflicted(
            ConflictedFileStatus::WithMarkers { .. } | ConflictedFileStatus::Manual { .. },
        ) => "Conflicted",
    }
}

#[cfg(test)]
mod tests;
