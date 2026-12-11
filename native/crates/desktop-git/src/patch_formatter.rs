use std::borrow::Cow;

use desktop_models::{
    AppFileStatusKind, DiffHunkHeader, DiffLine, DiffLineType, DiffSelection, TextDiff,
    WorkingDirectoryFileChange,
};

use crate::GitError;

const OPERATION_NAME: &str = "formatPatch";
const NULL_DEVICE: &str = "/dev/null";
const NO_NEWLINE_MARKER: &str = "\\ No newline at end of file\n";
const CONTEXT_MARKER: char = ' ';
const ADDITION_MARKER: char = '+';
const DELETION_MARKER: char = '-';

fn format_patch_header(from: Option<&str>, to: Option<&str>) -> String {
    let side = |path: Option<&str>, prefix: &str| {
        path.filter(|path| !path.is_empty())
            .map_or_else(|| NULL_DEVICE.to_owned(), |path| format!("{prefix}/{path}"))
    };
    format!("--- {}\n+++ {}\n", side(from, "a"), side(to, "b"))
}

fn format_patch_header_for_file(file: &WorkingDirectoryFileChange) -> String {
    match file.kind() {
        AppFileStatusKind::New | AppFileStatusKind::Untracked => {
            format_patch_header(None, Some(&file.path))
        }
        AppFileStatusKind::Renamed
        | AppFileStatusKind::Deleted
        | AppFileStatusKind::Modified
        | AppFileStatusKind::Copied
        | AppFileStatusKind::Conflicted => format_patch_header(Some(&file.path), Some(&file.path)),
    }
}

fn format_line_range(start_line: usize, line_count: usize) -> String {
    if line_count == 1 {
        start_line.to_string()
    } else {
        format!("{start_line},{line_count}")
    }
}

fn format_hunk_header(
    old_start_line: usize,
    old_line_count: usize,
    new_start_line: usize,
    new_line_count: usize,
) -> String {
    format!(
        "@@ -{} +{} @@\n",
        format_line_range(old_start_line, old_line_count),
        format_line_range(new_start_line, new_line_count)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineSide {
    Old,
    New,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineRole {
    Context,
    Change,
}

struct PatchLine<'a> {
    text: Cow<'a, str>,
    side: LineSide,
    role: LineRole,
}

impl<'a> PatchLine<'a> {
    fn verbatim(line: &'a DiffLine, side: LineSide, role: LineRole) -> Self {
        Self {
            text: Cow::Borrowed(&line.text),
            side,
            role,
        }
    }

    fn rewritten(marker: char, line: &DiffLine, side: LineSide, role: LineRole) -> Self {
        Self {
            text: Cow::Owned(format!("{marker}{}", line.content())),
            side,
            role,
        }
    }
}

#[derive(Default)]
struct HunkPatch {
    body: String,
    old_line_count: usize,
    new_line_count: usize,
    has_changes: bool,
}

impl HunkPatch {
    fn push(&mut self, line: &PatchLine<'_>, has_no_trailing_newline: bool) {
        self.body.push_str(&line.text);
        self.body.push('\n');
        match line.side {
            LineSide::Old => self.old_line_count += 1,
            LineSide::New => self.new_line_count += 1,
            LineSide::Both => {
                self.old_line_count += 1;
                self.new_line_count += 1;
            }
        }
        match line.role {
            LineRole::Change => self.has_changes = true,
            LineRole::Context => {}
        }
        if has_no_trailing_newline {
            self.body.push_str(NO_NEWLINE_MARKER);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PatchDirection {
    Forward,
    Reverse,
}

impl PatchDirection {
    fn hunk_header(self, header: &DiffHunkHeader, hunk: &HunkPatch) -> String {
        match self {
            Self::Forward => format_hunk_header(
                header.old_start_line,
                hunk.old_line_count,
                header.new_start_line,
                hunk.new_line_count,
            ),
            Self::Reverse => format_hunk_header(
                header.new_start_line,
                hunk.new_line_count,
                header.old_start_line,
                hunk.old_line_count,
            ),
        }
    }
}

fn format_hunks<'a>(
    diff: &'a TextDiff,
    direction: PatchDirection,
    patch_line: impl Fn(&'a DiffLine, usize) -> Option<PatchLine<'a>>,
) -> String {
    let mut patch = String::new();
    for hunk in &diff.hunks {
        let mut hunk_patch = HunkPatch::default();
        for (line, absolute_index) in hunk.lines.iter().zip(hunk.unified_diff_start..) {
            if let Some(patch_line) = patch_line(line, absolute_index) {
                hunk_patch.push(&patch_line, line.has_no_trailing_newline);
            }
        }
        if hunk_patch.has_changes {
            patch.push_str(&direction.hunk_header(&hunk.header, &hunk_patch));
            patch.push_str(&hunk_patch.body);
        }
    }
    patch
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnselectedDeletion {
    KeptAsContext,
    Dropped,
}

impl UnselectedDeletion {
    const fn of(kind: AppFileStatusKind) -> Self {
        match kind {
            AppFileStatusKind::New | AppFileStatusKind::Untracked => Self::Dropped,
            AppFileStatusKind::Modified
            | AppFileStatusKind::Deleted
            | AppFileStatusKind::Copied
            | AppFileStatusKind::Renamed
            | AppFileStatusKind::Conflicted => Self::KeptAsContext,
        }
    }
}

fn line_to_stage(
    line: &DiffLine,
    is_selected: bool,
    unselected_deletion: UnselectedDeletion,
) -> Option<PatchLine<'_>> {
    match (line.line_type, is_selected) {
        (DiffLineType::Hunk, _) | (DiffLineType::Add, false) => None,
        (DiffLineType::Context, _) => {
            Some(PatchLine::verbatim(line, LineSide::Both, LineRole::Context))
        }
        (DiffLineType::Add, true) => {
            Some(PatchLine::verbatim(line, LineSide::New, LineRole::Change))
        }
        (DiffLineType::Delete, true) => {
            Some(PatchLine::verbatim(line, LineSide::Old, LineRole::Change))
        }
        (DiffLineType::Delete, false) => match unselected_deletion {
            UnselectedDeletion::Dropped => None,
            UnselectedDeletion::KeptAsContext => Some(PatchLine::rewritten(
                CONTEXT_MARKER,
                line,
                LineSide::Both,
                LineRole::Context,
            )),
        },
    }
}

fn line_to_discard(line: &DiffLine, is_selected: bool) -> Option<PatchLine<'_>> {
    match (line.line_type, is_selected) {
        (DiffLineType::Hunk, _) | (DiffLineType::Delete, false) => None,
        (DiffLineType::Context, _) => {
            Some(PatchLine::verbatim(line, LineSide::Both, LineRole::Context))
        }
        (DiffLineType::Add, true) => Some(PatchLine::rewritten(
            DELETION_MARKER,
            line,
            LineSide::New,
            LineRole::Change,
        )),
        (DiffLineType::Delete, true) => Some(PatchLine::rewritten(
            ADDITION_MARKER,
            line,
            LineSide::Old,
            LineRole::Change,
        )),
        (DiffLineType::Add, false) => Some(PatchLine::rewritten(
            CONTEXT_MARKER,
            line,
            LineSide::Both,
            LineRole::Context,
        )),
    }
}

pub fn format_patch(
    file: &WorkingDirectoryFileChange,
    diff: &TextDiff,
) -> Result<String, GitError> {
    let unselected_deletion = UnselectedDeletion::of(file.kind());
    let patch = format_hunks(diff, PatchDirection::Forward, |line, absolute_index| {
        let is_selected = file.selection.is_selected(absolute_index);
        line_to_stage(line, is_selected, unselected_deletion)
    });
    if patch.is_empty() {
        log::debug!("formatPatch: empty path for {}", file.path);
        return Err(GitError::unexpected(
            OPERATION_NAME,
            "Could not generate a patch, no changes",
        ));
    }
    Ok(format!("{}{patch}", format_patch_header_for_file(file)))
}

pub fn format_patch_to_discard_changes(
    file_path: &str,
    diff: &TextDiff,
    selection: &DiffSelection,
) -> Option<String> {
    let patch = format_hunks(diff, PatchDirection::Reverse, |line, absolute_index| {
        line_to_discard(line, selection.is_selected(absolute_index))
    });
    if patch.is_empty() {
        return None;
    }
    let header = format_patch_header(Some(file_path), Some(file_path));
    Some(format!("{header}{patch}"))
}

#[cfg(test)]
mod tests;
