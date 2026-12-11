mod contents;
mod expanded;

use desktop_git::is_hidden_bidi_character;
use desktop_models::{
    DEFAULT_DIFF_EXPANSION_STEP, DiffHunk, DiffHunkExpansionType, DiffHunkHeader, DiffLine,
    DiffLineType, TextDiff, hunk_header_expansion_type, largest_line_number,
};

pub use self::{
    contents::{DiffFileContents, load_diff_file_contents},
    expanded::{DiffExpansion, expansion_request},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpansionDirection {
    Up,
    Down,
}

struct Expansion<'a> {
    hunk_index: usize,
    direction: ExpansionDirection,
    new_lines: &'a [String],
    step: usize,
}

struct Placement {
    hunk: DiffHunk,
    previous_end: usize,
    following_start: usize,
    shift: usize,
    reaches_end: bool,
}

fn diff_text(hunks: &[DiffHunk]) -> String {
    hunks
        .iter()
        .flat_map(|hunk| hunk.lines.iter())
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn header_line(header: &DiffHunkHeader) -> DiffLine {
    DiffLine::new(
        header.to_diff_line_representation(),
        DiffLineType::Hunk,
        None,
        None,
        None,
    )
}

fn merge_hunks(first: &DiffHunk, second: &DiffHunk) -> DiffHunk {
    let header = DiffHunkHeader::new(
        first.header.old_start_line,
        first.header.old_line_count + second.header.old_line_count,
        first.header.new_start_line,
        first.header.new_line_count + second.header.new_line_count,
    );
    let mut lines = vec![header_line(&header)];
    lines.extend(first.lines.iter().skip(1).cloned());
    lines.extend(second.lines.iter().skip(1).cloned());
    DiffHunk {
        header,
        unified_diff_start: first.unified_diff_start,
        unified_diff_end: first.unified_diff_start + lines.len().saturating_sub(1),
        expansion_type: first.expansion_type,
        lines,
    }
}

fn is_dummy_hunk(hunks: &[DiffHunk], index: usize) -> bool {
    hunks.get(index).is_some_and(|hunk| {
        index + 1 == hunks.len()
            && matches!(hunk.lines.as_slice(), [line] if line.line_type == DiffLineType::Hunk)
    })
}

fn adjacent_index(hunks: &[DiffHunk], expansion: &Expansion<'_>) -> Option<usize> {
    match expansion.direction {
        ExpansionDirection::Up => expansion.hunk_index.checked_sub(1),
        ExpansionDirection::Down => {
            Some(expansion.hunk_index + 1).filter(|index| *index < hunks.len())
        }
    }
}

fn line_range(diff: &TextDiff, hunk: &DiffHunk, expansion: &Expansion<'_>) -> (usize, usize, bool) {
    let header = &hunk.header;
    let (mut from, mut to) = match expansion.direction {
        ExpansionDirection::Up => (
            header.new_start_line.saturating_sub(expansion.step),
            header.new_start_line,
        ),
        ExpansionDirection::Down => {
            let end = header.new_start_line + header.new_line_count;
            (end, end + expansion.step)
        }
    };
    let adjacent_index = adjacent_index(&diff.hunks, expansion);
    let adjacent = adjacent_index.and_then(|index| diff.hunks.get(index));
    let mut is_merged = false;
    match (adjacent, expansion.direction) {
        (Some(adjacent), ExpansionDirection::Up) => {
            let limit = adjacent.header.new_start_line + adjacent.header.new_line_count;
            from = from.max(limit);
            is_merged = from == limit;
        }
        (Some(adjacent), ExpansionDirection::Down)
            if !adjacent_index.is_some_and(|index| is_dummy_hunk(&diff.hunks, index)) =>
        {
            let limit = adjacent.header.new_start_line;
            to = to.min(limit);
            is_merged = to == limit;
        }
        (Some(_), ExpansionDirection::Down)
        | (None, ExpansionDirection::Up | ExpansionDirection::Down) => {}
    }
    (from, to, is_merged)
}

fn context_lines(
    hunk: &DiffHunk,
    added: &[String],
    direction: ExpansionDirection,
) -> Vec<DiffLine> {
    let count = added.len();
    let header = &hunk.header;
    added
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let (old, new) = match direction {
                ExpansionDirection::Up => (
                    header.old_start_line.saturating_sub(count - index),
                    header.new_start_line.saturating_sub(count - index),
                ),
                ExpansionDirection::Down => (
                    header.old_start_line + header.old_line_count + index,
                    header.new_start_line + header.new_line_count + index,
                ),
            };
            DiffLine::new(
                format!(" {text}"),
                DiffLineType::Context,
                None,
                Some(old),
                Some(new),
            )
        })
        .collect()
}

fn expanded_header(hunk: &DiffHunk, count: usize, direction: ExpansionDirection) -> DiffHunkHeader {
    let header = &hunk.header;
    let (old_start, new_start) = match direction {
        ExpansionDirection::Up => (
            header.old_start_line.saturating_sub(count),
            header.new_start_line.saturating_sub(count),
        ),
        ExpansionDirection::Down => (header.old_start_line, header.new_start_line),
    };
    DiffHunkHeader::new(
        old_start,
        header.old_line_count + count,
        new_start,
        header.new_line_count + count,
    )
}

fn expanded_hunk(
    diff: &TextDiff,
    hunk: &DiffHunk,
    expansion: &Expansion<'_>,
    added: &[String],
) -> Option<DiffHunk> {
    let header = expanded_header(hunk, added.len(), expansion.direction);
    let first = hunk.lines.first()?;
    let header_line = DiffLine {
        old_line_number: first.old_line_number,
        new_line_number: first.new_line_number,
        has_no_trailing_newline: first.has_no_trailing_newline,
        ..header_line(&header)
    };
    let context = context_lines(hunk, added, expansion.direction);
    let rest = hunk.lines.iter().skip(1).cloned();
    let mut lines = vec![header_line];
    match expansion.direction {
        ExpansionDirection::Up => lines.extend(context.into_iter().chain(rest)),
        ExpansionDirection::Down => lines.extend(rest.chain(context)),
    }
    let previous = expansion
        .hunk_index
        .checked_sub(1)
        .and_then(|index| diff.hunks.get(index));
    Some(DiffHunk {
        header,
        unified_diff_start: hunk.unified_diff_start,
        unified_diff_end: hunk.unified_diff_end + added.len(),
        expansion_type: hunk_header_expansion_type(expansion.hunk_index, &header, previous),
        lines,
    })
}

fn placement(
    diff: &TextDiff,
    expanded: DiffHunk,
    expansion: &Expansion<'_>,
    count: usize,
    is_merged: bool,
) -> Placement {
    let index = expansion.hunk_index;
    let reaches_end =
        expanded.header.new_start_line + expanded.header.new_line_count > expansion.new_lines.len();
    let adjacent = adjacent_index(&diff.hunks, expansion).and_then(|index| diff.hunks.get(index));
    match (is_merged, adjacent, expansion.direction) {
        (true, Some(adjacent), ExpansionDirection::Up) => Placement {
            hunk: merge_hunks(adjacent, &expanded),
            previous_end: index.saturating_sub(1),
            following_start: index + 1,
            shift: count.saturating_sub(1),
            reaches_end,
        },
        (true, Some(adjacent), ExpansionDirection::Down) => Placement {
            hunk: merge_hunks(&expanded, adjacent),
            previous_end: index,
            following_start: index + 2,
            shift: count.saturating_sub(1),
            reaches_end,
        },
        (false, _, ExpansionDirection::Up | ExpansionDirection::Down)
        | (true, None, ExpansionDirection::Up | ExpansionDirection::Down) => Placement {
            hunk: expanded,
            previous_end: index,
            following_start: index + 1,
            shift: count,
            reaches_end,
        },
    }
}

fn following_hunks(diff: &TextDiff, placement: &Placement) -> Vec<DiffHunk> {
    if placement.reaches_end {
        return Vec::new();
    }
    let start = placement.following_start;
    diff.hunks
        .iter()
        .enumerate()
        .skip(start)
        .map(|(index, hunk)| {
            let is_recomputed = index == start && !is_dummy_hunk(&diff.hunks, index);
            DiffHunk {
                unified_diff_start: hunk.unified_diff_start + placement.shift,
                unified_diff_end: hunk.unified_diff_end + placement.shift,
                expansion_type: if is_recomputed {
                    hunk_header_expansion_type(start, &hunk.header, Some(&placement.hunk))
                } else {
                    hunk.expansion_type
                },
                ..hunk.clone()
            }
        })
        .collect()
}

fn expand(diff: &TextDiff, expansion: &Expansion<'_>) -> Option<TextDiff> {
    let hunk = diff.hunks.get(expansion.hunk_index)?;
    let (from, to, is_merged) = line_range(diff, hunk, expansion);
    let start = from.saturating_sub(1);
    let end = to.saturating_sub(1).min(expansion.new_lines.len());
    let added = expansion.new_lines.get(start..end).unwrap_or_default();
    if added.is_empty() {
        return None;
    }
    let expanded = expanded_hunk(diff, hunk, expansion, added)?;
    let placement = placement(diff, expanded, expansion, added.len(), is_merged);
    let following = following_hunks(diff, &placement);
    let mut hunks: Vec<DiffHunk> = diff
        .hunks
        .iter()
        .take(placement.previous_end)
        .cloned()
        .collect();
    hunks.push(placement.hunk);
    hunks.extend(following);
    let has_bidi = diff.has_hidden_bidi_characters
        || added
            .iter()
            .any(|line| line.chars().any(is_hidden_bidi_character));
    Some(TextDiff {
        text: diff_text(&hunks),
        max_line_number: largest_line_number(&hunks),
        has_hidden_bidi_characters: has_bidi,
        line_endings_change: diff.line_endings_change,
        hunks,
    })
}

pub fn expand_text_diff_hunk(
    diff: &TextDiff,
    hunk_index: usize,
    direction: ExpansionDirection,
    new_lines: &[String],
) -> Option<TextDiff> {
    expand(
        diff,
        &Expansion {
            hunk_index,
            direction,
            new_lines,
            step: DEFAULT_DIFF_EXPANSION_STEP,
        },
    )
}

pub fn expand_whole_text_diff(diff: &TextDiff, new_lines: &[String]) -> Option<TextDiff> {
    let mut result = diff.clone();
    loop {
        let direction = match result.hunks.as_slice() {
            [] => return Some(result),
            [only] if only.expansion_type != DiffHunkExpansionType::Up => return Some(result),
            [first, ..] if first.expansion_type == DiffHunkExpansionType::Up => {
                ExpansionDirection::Up
            }
            [_, ..] => ExpansionDirection::Down,
        };
        let expansion = Expansion {
            hunk_index: 0,
            direction,
            new_lines,
            step: new_lines.len(),
        };
        result = expand(&result, &expansion)?;
    }
}

pub fn text_diff_with_bottom_dummy_hunk(
    diff: &TextDiff,
    old_line_count: usize,
    new_line_count: usize,
) -> Option<TextDiff> {
    let last = diff.hunks.last()?;
    let old_start = last.header.old_start_line + last.header.old_line_count;
    let new_start = last.header.new_start_line + last.header.new_line_count;
    if new_start >= new_line_count {
        return None;
    }
    let header = DiffHunkHeader::new(
        old_start,
        (old_line_count + 1).saturating_sub(old_start),
        new_start,
        (new_line_count + 1).saturating_sub(new_start),
    );
    let dummy = DiffHunk {
        header,
        lines: vec![DiffLine::new(
            String::new(),
            DiffLineType::Hunk,
            None,
            None,
            None,
        )],
        unified_diff_start: last.unified_diff_end + 1,
        unified_diff_end: last.unified_diff_end + 1,
        expansion_type: DiffHunkExpansionType::Down,
    };
    let mut hunks = diff.hunks.clone();
    hunks.push(dummy);
    Some(TextDiff {
        text: diff_text(&hunks),
        hunks,
        ..diff.clone()
    })
}

#[cfg(test)]
mod tests;
