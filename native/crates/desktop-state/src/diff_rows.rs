use std::ops::Range;

mod split;

use desktop_models::{DiffHunk, DiffHunkExpansionType, DiffLine, DiffLineType, TextDiff};
use gpui_kit::SharedString;

pub use self::split::{SplitRow, split_diff_rows};

pub(crate) const TAB_STOP: usize = 8;
const MAXIMUM_INTRA_LINE_DIFF_LENGTH: usize = 1024;
const MINIMUM_LINE_NUMBER_DIGITS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffRowKind {
    Hunk,
    Context,
    Added,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChangeGroup {
    pub first_line: usize,
    pub line_count: usize,
    pub is_first_row: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HunkExpansion {
    Enabled,
    #[default]
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HunkHeaderRow {
    pub hunk_index: usize,
    pub expansion: DiffHunkExpansionType,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: DiffRowKind,
    pub content: SharedString,
    pub old_line_number: Option<usize>,
    pub new_line_number: Option<usize>,
    pub old_line_label: Option<SharedString>,
    pub new_line_label: Option<SharedString>,
    pub diff_line: Option<usize>,
    pub group: Option<ChangeGroup>,
    pub changed_range: Option<Range<usize>>,
    pub has_no_trailing_newline: bool,
    pub hunk: Option<HunkHeaderRow>,
}

struct ChangedLine<'a> {
    diff_line: usize,
    line: &'a DiffLine,
}

fn displayed(content: &str) -> &str {
    content.strip_suffix('\r').unwrap_or(content)
}

fn expand_tabs(content: &str, changed: Option<Range<usize>>) -> (String, Option<Range<usize>>) {
    let mut text = String::with_capacity(content.len());
    let mut column = 0;
    let mut start = None;
    let mut end = None;
    for (index, character) in content.chars().enumerate() {
        if let Some(range) = &changed {
            if index == range.start {
                start = Some(text.len());
            }
            if index == range.end {
                end = Some(text.len());
            }
        }
        if character == '\t' {
            let width = TAB_STOP - column % TAB_STOP;
            text.extend(std::iter::repeat_n(' ', width));
            column += width;
        } else {
            text.push(character);
            column += 1;
        }
    }
    let range = changed.and_then(|_| {
        let start = start?;
        let end = end.unwrap_or(text.len());
        (start < end).then_some(start..end)
    });
    (text, range)
}

fn common_prefix(before: &[char], after: &[char]) -> usize {
    before
        .iter()
        .zip(after)
        .take_while(|(left, right)| left == right)
        .count()
}

fn common_suffix(before: &[char], after: &[char]) -> usize {
    before
        .iter()
        .rev()
        .zip(after.iter().rev())
        .take_while(|(left, right)| left == right)
        .count()
}

fn relative_changes(before: &str, after: &str) -> (Range<usize>, Range<usize>) {
    let before: Vec<char> = before.chars().collect();
    let after: Vec<char> = after.chars().collect();
    let prefix = common_prefix(&before, &after);
    let before_rest = before.get(prefix..).unwrap_or_default();
    let after_rest = after.get(prefix..).unwrap_or_default();
    let suffix = common_suffix(before_rest, after_rest);
    (prefix..before.len() - suffix, prefix..after.len() - suffix)
}

fn is_short_enough(line: &DiffLine) -> bool {
    line.content().encode_utf16().count() < MAXIMUM_INTRA_LINE_DIFF_LENGTH
}

fn intra_line_changes(
    deleted: &[&ChangedLine<'_>],
    added: &[&ChangedLine<'_>],
) -> Vec<Option<(Range<usize>, Range<usize>)>> {
    if deleted.len() != added.len() {
        return Vec::new();
    }
    deleted
        .iter()
        .zip(added)
        .map(|(before, after)| {
            (is_short_enough(before.line) && is_short_enough(after.line)).then(|| {
                relative_changes(
                    displayed(before.line.content()),
                    displayed(after.line.content()),
                )
            })
        })
        .collect()
}

fn label(line_number: Option<usize>) -> Option<SharedString> {
    line_number.map(|number| number.to_string().into())
}

fn plain_row(kind: DiffRowKind, text: &str, line: &DiffLine) -> DiffRow {
    let (content, _) = expand_tabs(displayed(text), None);
    DiffRow {
        kind,
        content: content.into(),
        old_line_number: line.old_line_number,
        new_line_number: line.new_line_number,
        old_line_label: label(line.old_line_number),
        new_line_label: label(line.new_line_number),
        diff_line: None,
        group: None,
        changed_range: None,
        has_no_trailing_newline: false,
        hunk: None,
    }
}

fn changed_row(
    changed: &ChangedLine<'_>,
    kind: DiffRowKind,
    range: Option<Range<usize>>,
    group: ChangeGroup,
) -> DiffRow {
    let (content, changed_range) = expand_tabs(displayed(changed.line.content()), range);
    DiffRow {
        kind,
        content: content.into(),
        old_line_number: changed.line.old_line_number,
        new_line_number: changed.line.new_line_number,
        old_line_label: label(changed.line.old_line_number),
        new_line_label: label(changed.line.new_line_number),
        diff_line: Some(changed.diff_line),
        group: Some(group),
        changed_range,
        has_no_trailing_newline: changed.line.has_no_trailing_newline,
        hunk: None,
    }
}

fn flush_changes(pending: &mut Vec<ChangedLine<'_>>, rows: &mut Vec<DiffRow>) {
    let Some(first) = pending.first() else {
        return;
    };
    let group = ChangeGroup {
        first_line: first.diff_line,
        line_count: pending.len(),
        is_first_row: false,
    };
    let of_type = |line_type| {
        pending
            .iter()
            .filter(move |changed| changed.line.line_type == line_type)
            .collect::<Vec<_>>()
    };
    let deleted = of_type(DiffLineType::Delete);
    let added = of_type(DiffLineType::Add);
    let changes = intra_line_changes(&deleted, &added);
    let range_of = |index: usize| changes.get(index).cloned().flatten();
    let first_row = rows.len();
    for (index, changed) in deleted.iter().enumerate() {
        let range = range_of(index).map(|(before, _)| before);
        rows.push(changed_row(changed, DiffRowKind::Deleted, range, group));
    }
    for (index, changed) in added.iter().enumerate() {
        let range = range_of(index).map(|(_, after)| after);
        rows.push(changed_row(changed, DiffRowKind::Added, range, group));
    }
    if let Some(group) = rows.get_mut(first_row).and_then(|row| row.group.as_mut()) {
        group.is_first_row = true;
    }
    pending.clear();
}

fn hunk_row(
    hunk_index: usize,
    hunk: &DiffHunk,
    line: &DiffLine,
    expansion: HunkExpansion,
) -> DiffRow {
    let expansion = match expansion {
        HunkExpansion::Enabled => hunk.expansion_type,
        HunkExpansion::Disabled => DiffHunkExpansionType::None,
    };
    DiffRow {
        hunk: Some(HunkHeaderRow {
            hunk_index,
            expansion,
        }),
        ..plain_row(DiffRowKind::Hunk, &line.text, line)
    }
}

fn push_hunk_rows(
    hunk_index: usize,
    hunk: &DiffHunk,
    expansion: HunkExpansion,
    rows: &mut Vec<DiffRow>,
) {
    let mut pending = Vec::new();
    for (index, line) in hunk.lines.iter().enumerate() {
        match line.line_type {
            DiffLineType::Add | DiffLineType::Delete => pending.push(ChangedLine {
                diff_line: line
                    .original_line_number
                    .unwrap_or(hunk.unified_diff_start + index),
                line,
            }),
            DiffLineType::Hunk => {
                flush_changes(&mut pending, rows);
                rows.push(hunk_row(hunk_index, hunk, line, expansion));
            }
            DiffLineType::Context => {
                flush_changes(&mut pending, rows);
                rows.push(plain_row(DiffRowKind::Context, line.content(), line));
            }
        }
    }
    flush_changes(&mut pending, rows);
}

pub fn build_diff_rows(diff: &TextDiff, expansion: HunkExpansion) -> Vec<DiffRow> {
    let mut rows = Vec::new();
    for (hunk_index, hunk) in diff.hunks.iter().enumerate() {
        push_hunk_rows(hunk_index, hunk, expansion, &mut rows);
    }
    rows
}

pub fn line_number_digit_count(max_line_number: usize) -> u8 {
    let digits = max_line_number
        .checked_ilog10()
        .map_or(0, |magnitude| magnitude + 1);
    u8::try_from(digits)
        .unwrap_or(u8::MAX)
        .max(MINIMUM_LINE_NUMBER_DIGITS)
}

#[cfg(test)]
mod tests;
