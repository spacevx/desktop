mod contents;
mod display;

use std::{
    collections::{BTreeSet, HashMap},
    ops::Range,
};

pub use desktop_highlight::TokenClass;
use desktop_highlight::{HighlightRequest, content_lines, highlight};
use desktop_models::{DiffLineType, TextDiff};

use crate::{DiffRow, DiffRowKind};

pub(crate) use contents::{
    HighlightContents, load_committed_highlight_contents, load_highlight_contents,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxSpan {
    pub range: Range<usize>,
    pub class: TokenClass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileVersion {
    Old,
    New,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineStyle {
    Syntax(TokenClass),
    Changed,
}

pub type VersionSyntax = HashMap<usize, Box<[SyntaxSpan]>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffSyntax {
    old: VersionSyntax,
    new: VersionSyntax,
}

impl DiffSyntax {
    pub const fn new(old: VersionSyntax, new: VersionSyntax) -> Self {
        Self { old, new }
    }

    pub fn line(&self, version: FileVersion, line_number: usize) -> Option<&[SyntaxSpan]> {
        let lines = match version {
            FileVersion::Old => &self.old,
            FileVersion::New => &self.new,
        };
        lines.get(&line_number).map(AsRef::as_ref)
    }

    pub fn row(&self, row: &DiffRow) -> Option<&[SyntaxSpan]> {
        let old = || {
            row.old_line_number
                .and_then(|number| self.line(FileVersion::Old, number))
        };
        let new = || {
            row.new_line_number
                .and_then(|number| self.line(FileVersion::New, number))
        };
        match row.kind {
            DiffRowKind::Hunk => None,
            DiffRowKind::Added => new(),
            DiffRowKind::Deleted => old(),
            DiffRowKind::Context => old().or_else(new),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LineFilters {
    pub(crate) old: BTreeSet<usize>,
    pub(crate) new: BTreeSet<usize>,
}

pub(crate) fn line_filters(diff: &TextDiff) -> LineFilters {
    let lines = || diff.hunks.iter().flat_map(|hunk| &hunk.lines);
    let has_added = lines().any(|line| line.line_type == DiffLineType::Add);
    let has_deleted = lines().any(|line| line.line_type == DiffLineType::Delete);
    let prefers_new = has_added && !has_deleted;
    let mut filters = LineFilters::default();
    for line in lines() {
        let index = |number: usize| number.saturating_sub(1);
        match (line.old_line_number, line.new_line_number) {
            (Some(_), Some(new)) if prefers_new => {
                filters.new.insert(index(new));
            }
            (Some(old), _) => {
                filters.old.insert(index(old));
            }
            (None, Some(new)) => {
                filters.new.insert(index(new));
            }
            (None, None) => {}
        }
    }
    filters
}

pub(crate) fn highlight_version(
    path: &str,
    contents: Option<&str>,
    lines: &BTreeSet<usize>,
) -> VersionSyntax {
    let Some(contents) = contents else {
        return VersionSyntax::new();
    };
    let request = HighlightRequest {
        path,
        contents,
        lines,
    };
    let tokens = match highlight(&request) {
        Ok(tokens) => tokens,
        Err(error) => {
            log::error!("cannot highlight {path}: {error}");
            return VersionSyntax::new();
        }
    };
    content_lines(contents)
        .enumerate()
        .filter_map(|(index, line)| {
            let spans = tokens.get(&index)?;
            Some((index.saturating_add(1), display::display_spans(line, spans)))
        })
        .collect()
}

fn is_valid(content: &str, range: &Range<usize>) -> bool {
    range.start < range.end
        && range.end <= content.len()
        && content.is_char_boundary(range.start)
        && content.is_char_boundary(range.end)
}

fn clip(range: &Range<usize>, bounds: &Range<usize>) -> Option<Range<usize>> {
    let clipped = range.start.max(bounds.start)..range.end.min(bounds.end);
    (clipped.start < clipped.end).then_some(clipped)
}

pub fn styled_ranges<'a>(
    content: &'a str,
    syntax: &'a [SyntaxSpan],
    changed: Option<Range<usize>>,
) -> impl Iterator<Item = (Range<usize>, LineStyle)> + 'a {
    let end = content.len();
    let changed = changed
        .filter(|range| is_valid(content, range))
        .unwrap_or(end..end);
    let spans = syntax
        .iter()
        .filter(move |span| is_valid(content, &span.range));
    let outside = |bounds: Range<usize>| {
        spans.clone().filter_map(move |span| {
            clip(&span.range, &bounds).map(|range| (range, LineStyle::Syntax(span.class)))
        })
    };
    let inside = (changed.start < changed.end).then(|| (changed.clone(), LineStyle::Changed));
    outside(0..changed.start)
        .chain(inside)
        .chain(outside(changed.end..end))
}

#[cfg(test)]
mod tests;
